use location_client::{
	conversions::SourcePoints,
	coordinates::{EcefPoint, EnuPoint, LlhPoint},
};
use location_mcp_server::files::{FileError, PointLocation, csv::parse};

/// The points of a file, without their locations.
fn points(text: &str) -> Result<SourcePoints, FileError> {
	parse(text).map(|file| file.points)
}

fn invalid(text: &str) -> FileError {
	FileError::Invalid(text.to_owned())
}

fn llh(latitude: f64, longitude: f64, height: f64) -> LlhPoint {
	LlhPoint {
		latitude,
		longitude,
		height,
	}
}

#[test]
fn columns_decide_the_frame_regardless_of_case() {
	assert_eq!(
		points("LATITUDE,Longitude,height\n1,2,3\n"),
		Ok(SourcePoints::Llh(vec![llh(1.0, 2.0, 3.0)]))
	);
	assert_eq!(
		points("z,y,x\n3,2,1\n"),
		Ok(SourcePoints::Ecef(vec![EcefPoint {
			x: 1.0,
			y: 2.0,
			z: 3.0
		}]))
	);
	assert_eq!(
		points("east,north,up\n1,2,3\n4,5,6\n"),
		Ok(SourcePoints::Enu(vec![
			EnuPoint {
				east: 1.0,
				north: 2.0,
				up: 3.0
			},
			EnuPoint {
				east: 4.0,
				north: 5.0,
				up: 6.0
			}
		]))
	);
}

#[test]
fn headers_and_values_may_have_surrounding_spaces() {
	assert_eq!(
		points(" Latitude , Longitude \n 48.5 , -2.25 \n"),
		Ok(SourcePoints::Llh(vec![llh(48.5, -2.25, 0.0)]))
	);
}

#[test]
fn height_defaults_to_zero_and_is_read_when_present() {
	assert_eq!(
		points("latitude,longitude\n1,2\n"),
		Ok(SourcePoints::Llh(vec![llh(1.0, 2.0, 0.0)]))
	);
	assert_eq!(
		points("latitude,longitude,height\n1,2,35.5\n"),
		Ok(SourcePoints::Llh(vec![llh(1.0, 2.0, 35.5)]))
	);
}

#[test]
fn other_columns_are_ignored_even_when_quoted_with_commas() {
	assert_eq!(
		points("name,latitude,longitude,note\n\"Paris, France\",48.85,2.35,x\nRome,41.9,12.5,y\n"),
		Ok(SourcePoints::Llh(vec![
			llh(48.85, 2.35, 0.0),
			llh(41.9, 12.5, 0.0)
		]))
	);
}

#[test]
fn blank_lines_are_skipped_and_line_numbers_stay_the_files() {
	assert_eq!(
		points("latitude,longitude\n1,2\n\n3,4\n"),
		Ok(SourcePoints::Llh(vec![
			llh(1.0, 2.0, 0.0),
			llh(3.0, 4.0, 0.0)
		]))
	);
	assert_eq!(
		points("latitude,longitude\n1,2\n\n3,abc\n"),
		Err(invalid("line 4: `longitude` is not a finite number."))
	);
}

#[test]
fn a_bad_value_names_the_line_and_the_column() {
	assert_eq!(
		points("x,y,z\n1,2,3\n4,5,six\n"),
		Err(invalid("line 3: `z` is not a finite number."))
	);
}

#[test]
fn a_value_that_is_not_finite_is_rejected() {
	assert_eq!(
		points("latitude,longitude\nNaN,2\n"),
		Err(invalid("line 2: `latitude` is not a finite number."))
	);
	assert_eq!(
		points("latitude,longitude\n1,inf\n"),
		Err(invalid("line 2: `longitude` is not a finite number."))
	);
}

#[test]
fn an_empty_value_is_not_a_number() {
	assert_eq!(
		points("latitude,longitude\n1,\n"),
		Err(invalid("line 2: `longitude` is not a finite number."))
	);
}

#[test]
fn columns_of_two_frames_are_rejected() {
	assert_eq!(
		points("latitude,longitude,x,y,z\n1,2,3,4,5\n"),
		Err(invalid("the columns mix the frames `llh` and `ecef`."))
	);
	assert_eq!(
		points("latitude,x,east\n1,2,3\n"),
		Err(invalid(
			"the columns mix the frames `llh`, `ecef` and `enu`."
		))
	);
	assert_eq!(
		points("height,east,north,up\n1,2,3,4\n"),
		Err(invalid("the columns mix the frames `llh` and `enu`."))
	);
}

#[test]
fn a_missing_required_column_is_named_with_its_frame() {
	assert_eq!(
		points("latitude,height\n1,2\n"),
		Err(invalid(
			"the column `longitude` is missing for the frame `llh`."
		))
	);
	assert_eq!(
		points("x,z\n1,2\n"),
		Err(invalid("the column `y` is missing for the frame `ecef`."))
	);
	assert_eq!(
		points("east,north\n1,2\n"),
		Err(invalid("the column `up` is missing for the frame `enu`."))
	);
}

#[test]
fn a_duplicate_column_is_rejected_after_trimming_and_lowercasing() {
	assert_eq!(
		points("latitude, Latitude ,longitude\n1,2,3\n"),
		Err(invalid("the column `latitude` appears twice."))
	);
}

#[test]
fn a_header_without_coordinate_columns_is_rejected() {
	let message = "no coordinate columns: the header needs latitude and longitude, x, y and z, or east, north and up.";
	assert_eq!(points("name,note\na,b\n"), Err(invalid(message)));
	assert_eq!(points(""), Err(invalid(message)));
}

#[test]
fn a_record_with_the_wrong_number_of_fields_names_the_line() {
	assert_eq!(
		points("a,latitude,longitude,b\n1,2,3,4\n5,6,7\n"),
		Err(invalid("line 3: 3 fields where the header has 4."))
	);
}

#[test]
fn a_header_without_records_gives_no_points_of_its_frame() {
	assert_eq!(
		points("latitude,longitude\n"),
		Ok(SourcePoints::Llh(Vec::new()))
	);
	assert_eq!(points("x,y,z"), Ok(SourcePoints::Ecef(Vec::new())));
}

#[test]
fn points_keep_the_order_of_the_file() {
	assert_eq!(
		points("latitude,longitude\n3,3\n1,1\n2,2\n"),
		Ok(SourcePoints::Llh(vec![
			llh(3.0, 3.0, 0.0),
			llh(1.0, 1.0, 0.0),
			llh(2.0, 2.0, 0.0)
		]))
	);
}

#[test]
fn each_point_is_located_by_the_line_its_record_starts_on() {
	let text = "name,latitude,longitude\n\"Paris,\nFrance\",1,2\n\n\nRome,3,4\r\nOslo,5,6\n";
	assert_eq!(
		parse(text).map(|file| file.locations),
		Ok(vec![
			PointLocation::Line(2),
			PointLocation::Line(6),
			PointLocation::Line(7)
		])
	);
}
