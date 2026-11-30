/*!
 * llhToEcef and ecefToLlh are ports of Geocentric::IntForward and Geocentric::IntReverse from
 * GeographicLib's Geocentric.cpp, restricted to the oblate WGS 84 ellipsoid and to points within
 * ±1e9 m of the center: the spherical, prolate and far-away branches of the reverse are left out.
 *
 * Copyright (c) Charles Karney (2008-2022), licensed under the MIT/X11 License.
 * For more information, see https://geographiclib.sourceforge.io/
 *
 * Permission is hereby granted, free of charge, to any person obtaining a copy of this software
 * and associated documentation files (the "Software"), to deal in the Software without
 * restriction, including without limitation the rights to use, copy, modify, merge, publish,
 * distribute, sublicense, and/or sell copies of the Software, and to permit persons to whom the
 * Software is furnished to do so, subject to the following conditions:
 *
 * The above copyright notice and this permission notice shall be included in all copies or
 * substantial portions of the Software.
 *
 * THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED, INCLUDING
 * BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND
 * NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM,
 * DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
 * OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE.
 *
 * The reverse is the closed form of H. Vermeille, Direct transformation from geocentric
 * coordinates to geodetic coordinates, J. Geodesy 76, 451–454 (2002),
 * https://doi.org/10.1007/s00190-002-0273-6, made accurate for every finite input, inside the
 * evolute too, in appendix B of C. F. F. Karney, Geodesics on an ellipsoid of revolution (2011),
 * https://arxiv.org/abs/1102.1215v1.
 */

import { Math as GeographicMath } from "geographiclib-geodesic";
import { atan2d, type SinCos } from "./angles.ts";
import type { Ecef, Llh } from "./coordinates.ts";
import { WGS84 } from "./wgs84.ts";

/** 1 − e² = (1 − f)². */
const E2M: number = (1 - WGS84.f) ** 2;
/** e⁴. */
const E4: number = WGS84.e2 ** 2;

/** Converts geodetic coordinates to ECEF. */
export function llhToEcef(point: Llh): Ecef {
	const { s: sphi, c: cphi }: SinCos = GeographicMath.sincosd(point.latitude);
	const { s: slam, c: clam }: SinCos = GeographicMath.sincosd(point.longitude);
	// Radius of curvature in the prime vertical.
	const n: number = WGS84.a / Math.sqrt(1 - WGS84.e2 * sphi * sphi);
	const r: number = (n + point.height) * cphi;
	return {
		x: r * clam,
		y: r * slam,
		z: (E2M * n + point.height) * sphi,
	};
}

/**
 * Converts ECEF coordinates to geodetic ones without iteration; the result is finite for every
 * point within ±1e9 m of the center, the center included. Points on the polar axis get
 * longitude 0, and longitudes come out in [−180, 180].
 */
export function ecefToLlh(point: Ecef): Llh {
	const { x: X, y: Y, z: Z }: Ecef = point;
	const R: number = Math.hypot(X, Y);
	const slam: number = R !== 0 ? Y / R : 0;
	const clam: number = R !== 0 ? X / R : 1;
	const p: number = (R / WGS84.a) ** 2;
	const q: number = E2M * (Z / WGS84.a) ** 2;
	const r: number = (p + q - E4) / 6;
	let sphi: number;
	let cphi: number;
	let h: number;
	if (!(E4 * q === 0 && r <= 0)) {
		// Avoid possible division by zero when r = 0 by multiplying the equations for s and t
		// by r^3 and r, respectively.
		const S: number = (E4 * p * q) / 4; // S = r^3 * s
		const r2: number = r * r;
		const r3: number = r * r2;
		const disc: number = S * (2 * r3 + S);
		let u: number = r;
		if (disc >= 0) {
			let T3: number = S + r3;
			// Pick the sign on the sqrt to maximize abs(T3), which minimizes the loss of precision
			// due to cancellation. The result is unchanged because of the way T is used in u.
			T3 += T3 < 0 ? -Math.sqrt(disc) : Math.sqrt(disc); // T3 = (r * t)^3
			// Math.cbrt returns the real root: cbrt(-8) = -2.
			const T: number = Math.cbrt(T3); // T = r * t
			// T can be zero, but then r2 / T -> 0.
			u += T + (T !== 0 ? r2 / T : 0);
		} else {
			// T is complex, but the way u is defined the result is real.
			const ang: number = Math.atan2(Math.sqrt(-disc), -(S + r3));
			// Of the three possible cube roots, choose the one that avoids cancellation;
			// disc < 0 implies r < 0.
			u += 2 * r * Math.cos(ang / 3);
		}
		const v: number = Math.sqrt(u * u + E4 * q); // guaranteed positive
		// Avoid the loss of accuracy when u < 0. Underflow doesn't occur in e4 * q / (v - u)
		// because u ~ e^4 when q is small and u < 0.
		const uv: number = u < 0 ? (E4 * q) / (v - u) : u + v; // u + v, guaranteed positive
		// Guard against w going negative due to roundoff in uv - q.
		const w: number = Math.max(0, (WGS84.e2 * (uv - q)) / (2 * v));
		// Rearranged to avoid the loss of accuracy of a subtraction; uv > 0 and w >= 0 rule out
		// a division by 0.
		const k: number = uv / (Math.sqrt(uv + w * w) + w);
		const k2: number = k + WGS84.e2;
		const d: number = (k * R) / k2;
		const H: number = Math.hypot(Z / k, R / k2);
		sphi = Z / k / H;
		cphi = R / k2 / H;
		h = (1 - E2M / k) * Math.hypot(d, Z);
	} else {
		// e4 * q == 0 && r <= 0: the equatorial plane inside the evolute, where the general
		// formulas give k = 0 and 0/0. Take the limit z -> 0, k -> e2 * sqrt(q) / sqrt(e4 - p).
		const zz: number = Math.sqrt((E4 - p) / E2M);
		const xx: number = Math.sqrt(p);
		const H: number = Math.hypot(zz, xx);
		sphi = zz / H;
		cphi = xx / H;
		if (Z < 0) {
			sphi = -sphi; // for tiny negative Z
		}
		h = (-WGS84.a * E2M * H) / WGS84.e2;
	}
	return {
		latitude: atan2d(sphi, cphi),
		longitude: atan2d(slam, clam),
		height: h,
	};
}
