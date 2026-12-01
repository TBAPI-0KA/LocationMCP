//! CSV files of points: a header row whose columns decide the frame, then one point per record.

use ::csv::{ErrorKind, Position, ReaderBuilder, StringRecord, Trim};
use location_client::{
	conversions::SourcePoints,
	coordinates::{EcefPoint, EnuPoint, Frame, LlhPoint},
};

use super::{FileError, FilePoints, PointLocation};

const LLH_COLUMNS: [&str; 3] = ["latitude", "longitude", "height"];
const ECEF_COLUMNS: [&str; 3] = ["x", "y", "z"];
const ENU_COLUMNS: [&str; 3] = ["east", "north", "up"];

/// Parses a CSV file of points, each located by its line. The header names the columns of one
/// frame, in any order and case, and other columns are ignored.
///
/// # Errors
///
/// `FileError::Invalid` when the header does not name the columns of exactly one frame, or a
/// record is malformed or holds a value that is not a finite number.
pub fn parse(text: &str) -> Result<FilePoints, FileError> {
	let mut reader = ReaderBuilder::new()
		.trim(Trim::All)
		.from_reader(text.as_bytes());
	let header: Vec<String> = reader
		.headers()
		.map_err(|error| csv_error(text, &error))?
		.iter()
		.map(str::to_ascii_lowercase)
		.collect();
	let frame = frame_of(&header)?;
	let (names, required) = match frame {
		Frame::Llh => (LLH_COLUMNS, 2),
		Frame::Ecef => (ECEF_COLUMNS, 3),
		Frame::Enu => (ENU_COLUMNS, 3),
	};
	let mut indexes: [Option<usize>; 3] = [None; 3];
	for (slot, name) in indexes.iter_mut().zip(names) {
		for (index, column) in header.iter().enumerate() {
			if column == name {
				if slot.is_some() {
					return Err(invalid(format!("the column `{name}` appears twice.")));
				}
				*slot = Some(index);
			}
		}
	}
	for (slot, name) in indexes.iter().zip(names).take(required) {
		if slot.is_none() {
			return Err(invalid(format!(
				"the column `{name}` is missing for the frame `{frame}`."
			)));
		}
	}

	let mut lines = Lines::new(text);
	let mut values: Vec<[f64; 3]> = Vec::new();
	let mut locations = Vec::new();
	let mut record = StringRecord::new();
	loop {
		// The reader's position is where the record it reads next starts.
		let location = PointLocation::Line(lines.of(reader.position()));
		if !reader
			.read_record(&mut record)
			.map_err(|error| csv_error(text, &error))?
		{
			break;
		}
		let mut row = [0.0; 3];
		for ((value, slot), name) in row.iter_mut().zip(indexes).zip(names) {
			if let Some(index) = slot {
				*value = number(&record, index).ok_or_else(|| {
					invalid(format!("{location}: `{name}` is not a finite number."))
				})?;
			}
		}
		values.push(row);
		locations.push(location);
	}
	let points = match frame {
		Frame::Llh => SourcePoints::Llh(
			values
				.into_iter()
				.map(|[latitude, longitude, height]| LlhPoint {
					latitude,
					longitude,
					height,
				})
				.collect(),
		),
		Frame::Ecef => SourcePoints::Ecef(
			values
				.into_iter()
				.map(|[x, y, z]| EcefPoint { x, y, z })
				.collect(),
		),
		Frame::Enu => SourcePoints::Enu(
			values
				.into_iter()
				.map(|[east, north, up]| EnuPoint { east, north, up })
				.collect(),
		),
	};
	Ok(FilePoints { points, locations })
}

/// The frame the columns name; any column of a frame counts as naming it.
fn frame_of(header: &[String]) -> Result<Frame, FileError> {
	let present: Vec<Frame> = [
		(Frame::Llh, LLH_COLUMNS),
		(Frame::Ecef, ECEF_COLUMNS),
		(Frame::Enu, ENU_COLUMNS),
	]
	.into_iter()
	.filter(|(_, names)| header.iter().any(|column| names.contains(&column.as_str())))
	.map(|(frame, _)| frame)
	.collect();
	match present.as_slice() {
		[] => Err(invalid(
			"no coordinate columns: the header needs latitude and longitude, x, y and z, or east, north and up."
				.to_owned(),
		)),
		[frame] => Ok(*frame),
		[init @ .., last] => {
			let names: Vec<String> = init.iter().map(|frame| quoted(*frame)).collect();
			Err(invalid(format!(
				"the columns mix the frames {} and {}.",
				names.join(", "),
				quoted(*last)
			)))
		}
	}
}

fn number(record: &StringRecord, index: usize) -> Option<f64> {
	record
		.get(index)?
		.parse::<f64>()
		.ok()
		.filter(|value| value.is_finite())
}

/// `line N: ` for the record at `position`, or nothing without one.
fn line_prefix(text: &str, position: Option<&Position>) -> String {
	position.map_or_else(String::new, |position| {
		format!("{}: ", PointLocation::Line(Lines::new(text).of(position)))
	})
}

/// Counts the lines of a file up to its records as they are read, so that locating every record
/// scans the text once.
struct Lines<'a> {
	bytes: &'a [u8],
	/// The offset up to which the line breaks are counted.
	counted: usize,
	breaks: usize,
}

impl<'a> Lines<'a> {
	fn new(text: &'a str) -> Self {
		Self {
			bytes: text.as_bytes(),
			counted: 0,
			breaks: 0,
		}
	}

	/// The line of the file where the record at `position` starts, for records in file order. The
	/// csv crate's own line number does not count the blank lines it skips, and its byte offset
	/// points at them.
	fn of(&mut self, position: &Position) -> usize {
		let start = usize::try_from(position.byte())
			.map_or(self.bytes.len(), |byte| byte.min(self.bytes.len()))
			.max(self.counted);
		self.breaks += self.bytes[self.counted..start]
			.split(|byte| *byte == b'\n')
			.count()
			- 1;
		self.counted = start;
		let blank = self.bytes[start..]
			.iter()
			.take_while(|byte| matches!(**byte, b'\n' | b'\r'))
			.filter(|byte| **byte == b'\n')
			.count();
		self.breaks + 1 + blank
	}
}

fn csv_error(text: &str, error: &::csv::Error) -> FileError {
	match error.kind() {
		ErrorKind::UnequalLengths {
			pos,
			expected_len,
			len,
		} => invalid(format!(
			"{}{len} fields where the header has {expected_len}.",
			line_prefix(text, pos.as_ref())
		)),
		_ => invalid(format!(
			"{}not a valid CSV record.",
			line_prefix(text, error.position())
		)),
	}
}

fn quoted(frame: Frame) -> String {
	format!("`{frame}`")
}

fn invalid(text: String) -> FileError {
	FileError::Invalid(text)
}
