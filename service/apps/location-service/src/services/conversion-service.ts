import type {
	ConversionRequest,
	ConvertedPoint,
	LlhPoint,
} from "@location-mcp/contracts";
import type { Ecef } from "@location-mcp/geodesy";
import {
	ecefToEnu,
	ecefToLlh,
	enuToEcef,
	llhToEcef,
} from "@location-mcp/geodesy";

export interface IConversionService {
	/** Converts the request's point from its frame to the target frame, around the origin for ENU. */
	convert(request: ConversionRequest): ConvertedPoint;
}

/** Converts through ECEF; a conversion within one frame returns the point as it is. */
export class ConversionService implements IConversionService {
	public convert(request: ConversionRequest): ConvertedPoint {
		if (request.from === request.to) {
			return request.point;
		}
		const ecef: Ecef = this.toEcef(request);
		switch (request.to) {
			case "llh":
				return ecefToLlh(ecef);
			case "ecef":
				return ecef;
			case "enu":
				return ecefToEnu(ecef, this.originOf(request));
		}
	}

	private toEcef(request: ConversionRequest): Ecef {
		switch (request.from) {
			case "llh":
				return llhToEcef(request.point);
			case "ecef":
				return request.point;
			case "enu":
				return enuToEcef(request.point, this.originOf(request));
		}
	}

	/** The schema requires the origin of every conversion that involves ENU. */
	private originOf(request: ConversionRequest): LlhPoint {
		if (request.origin === undefined) {
			throw new Error("A conversion involving enu needs an origin.");
		}
		return request.origin;
	}
}
