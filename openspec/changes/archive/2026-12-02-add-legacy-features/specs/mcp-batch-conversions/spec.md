## MODIFIED Requirements

### Requirement: Allowlisted directories

`convert_file` SHALL read only a regular file that lies, after its path is made absolute against the server's working directory and canonicalized with every symbolic link resolved, inside one of the directories of `[files] roots` or, for a client that negotiated a revision earlier than 2026-07-28 and declared `roots`, inside one of that client's roots as the `mcp-legacy-features` requirements describe, and SHALL answer any other path with an `isError` result that names the allowed directories.

#### Scenario: File inside a root

- **WHEN** a client calls `convert_file` with `samples/capitals.csv` and the server's working directory is the repository root
- **THEN** the file is read and converted

#### Scenario: Outside every root

- **WHEN** the path lies outside the configured roots and any client roots
- **THEN** the result is an `isError` result that names the allowed directories, and the file is not read

#### Scenario: Traversal out of a root

- **WHEN** a client calls `convert_file` with a path that starts inside a root and leaves it through `..` segments
- **THEN** the result is an `isError` result naming the allowed directories, and the file is not read

#### Scenario: Symbolic link out of a root

- **WHEN** a client calls `convert_file` with a path inside a root that is a symbolic link to a file outside every root
- **THEN** the result is an `isError` result naming the allowed directories, and the file is not read

#### Scenario: Directory

- **WHEN** a client calls `convert_file` with the path of a directory inside a root
- **THEN** the result is an `isError` result saying that the path is not a regular file

#### Scenario: Missing file

- **WHEN** a client calls `convert_file` with a path inside a root that does not exist
- **THEN** the result is an `isError` result saying that the file was not found

#### Scenario: Inside a client root

- **WHEN** a client that negotiated 2025-11-25 and declared `roots` calls `convert_file` with a file inside one of its roots that is not under a configured root
- **THEN** the file is read

#### Scenario: Client root ignored on 2026-07-28

- **WHEN** a client that negotiated 2026-07-28 calls `convert_file` with a file outside the configured roots
- **THEN** the result is an `isError` result that names the allowed directories, and no roots request was sent

#### Scenario: Link out of a client root

- **WHEN** a legacy client calls `convert_file` with a path inside its root that resolves through a symbolic link to a file outside every root
- **THEN** the result is an `isError` result that names the allowed directories
