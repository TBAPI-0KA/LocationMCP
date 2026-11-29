# coordinate-conversion Specification

## Purpose
Immediate conversion of a single point between the LLH, ECEF and ENU frames over REST, and the validation that every coordinate the API accepts goes through.

## Requirements

### Requirement: Single conversion

`POST /api/v1/conversions` SHALL convert `point` from frame `from` to frame `to`, each one of `llh`, `ecef` and `enu`, and answer 200 with the converted `point` in the members of the target frame.

#### Scenario: LLH to ECEF

- **WHEN** a client converts the point of the EPSG Guidance Note 7-2 method 9602 example from `llh` to `ecef`
- **THEN** the response is 200 with `x`, `y` and `z` matching the published values within 1 mm

#### Scenario: ECEF to LLH

- **WHEN** a client converts the published ECEF values of that example from `ecef` to `llh`
- **THEN** the response is 200 with `latitude` and `longitude` within 0.001″ and `height` within 1 mm of the published values

#### Scenario: Same frame

- **WHEN** `from` and `to` are both `llh` and the point omits `height`
- **THEN** the response carries the same latitude and longitude with `height` 0

### Requirement: ENU origin

A conversion from or to `enu` SHALL take place in the local tangent plane of the LLH `origin`, which it SHALL require; an `origin` given for a conversion between `llh` and `ecef` SHALL be ignored.

#### Scenario: Origin missing

- **WHEN** a client converts from `llh` to `enu` without `origin`
- **THEN** the response is 400 validation problem details with an error at pointer `#/origin`

#### Scenario: Origin itself

- **WHEN** a client converts the origin's own coordinates from `llh` to `enu`
- **THEN** `east`, `north` and `up` are 0 within 1e-6 m

#### Scenario: Origin ignored

- **WHEN** a client converts from `llh` to `ecef` with an `origin`
- **THEN** the result equals that of the same conversion without it

### Requirement: Coordinate validation

The API SHALL accept coordinates only with latitude in [−90, 90], longitude in [−180, 180], heights and ECEF and ENU components within ±1e9 m, finite numbers and no unknown members, LLH `height` defaulting to 0, and SHALL answer a violation with 400 validation problem details naming each invalid field.

#### Scenario: Latitude out of range

- **WHEN** a conversion request carries latitude 90.5
- **THEN** the response is 400 with an error at `#/point/latitude`

#### Scenario: Infinite number

- **WHEN** a conversion request carries the JSON number `1e999`, which parses as infinity, as `x`
- **THEN** the response is 400 with an error at `#/point/x`

#### Scenario: Range boundaries

- **WHEN** a conversion request carries latitude −90 and longitude 180
- **THEN** the response is 200

#### Scenario: Unknown member

- **WHEN** an LLH point carries `heigth` instead of `height`
- **THEN** the response is 400 with an error at `#/point/heigth`
