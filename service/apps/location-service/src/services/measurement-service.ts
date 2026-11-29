import type {
	AreaRequest,
	AreaResult,
	DestinationRequest,
	DestinationResult,
	DistanceRequest,
	DistanceResult,
} from "@location-mcp/contracts";
import {
	chordDistance,
	geodesicDirect,
	geodesicInverse,
	geodesicPolygon,
	llhToEcef,
	sphericalInverse,
} from "@location-mcp/geodesy";

export interface IMeasurementService {
	distance(request: DistanceRequest): DistanceResult;
	destination(request: DestinationRequest): DestinationResult;
	area(request: AreaRequest): AreaResult;
}

/** Maps measurement requests onto the geodesy package, which says which azimuths exist. */
export class MeasurementService implements IMeasurementService {
	public distance({ from, to, method }: DistanceRequest): DistanceResult {
		switch (method) {
			case "geodesic":
				return { method, ...geodesicInverse(from, to) };
			case "haversine":
				return { method, ...sphericalInverse(from, to) };
			case "chord":
				return {
					method,
					distance: chordDistance(llhToEcef(from), llhToEcef(to)),
				};
		}
	}

	public destination({
		origin,
		azimuth,
		distance,
	}: DestinationRequest): DestinationResult {
		return geodesicDirect(origin, azimuth, distance);
	}

	public area({ vertices }: AreaRequest): AreaResult {
		return geodesicPolygon(vertices);
	}
}
