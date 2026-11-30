# api-documentation Specification

## Purpose
How the location service describes its REST API: the OpenAPI document generated from its request and response schemas, and the interactive reference built on that document.

## Requirements

### Requirement: OpenAPI document

`GET /api/v1/openapi.json` SHALL answer 200 with an OpenAPI 3.1 document describing every endpoint the service serves, with its parameters, request body and responses.

#### Scenario: Valid document

- **WHEN** the document is validated against the OpenAPI 3.1 specification
- **THEN** validation reports no error

#### Scenario: Complete document

- **WHEN** the document's operations are compared with the routes the service serves, the document and the reference page excepted
- **THEN** every route appears with its method and path

### Requirement: Problem responses documented

The OpenAPI document SHALL describe each error response of an endpoint as `application/problem+json` with a problem details schema, which for a domain error SHALL fix its problem `type` and extension members.

#### Scenario: Validation response

- **WHEN** the document is read
- **THEN** the 400 response of `POST /api/v1/conversions` offers two schemas: one whose `type` is the constant `/api/v1/problems/validation-error` and which has an `errors` member, and the plain problem details of a body that is not JSON

### Requirement: API reference

`GET /docs` SHALL answer 200 with an HTML page presenting the interactive API reference for the OpenAPI document.

#### Scenario: Reference page

- **WHEN** a client requests `GET /docs`
- **THEN** the response is 200 `text/html`, and the page loads its document from `/api/v1/openapi.json`
