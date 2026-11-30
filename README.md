# xacro

[![Crates.io](https://img.shields.io/crates/v/xacro.svg)](https://crates.io/crates/xacro)
[![Documentation](https://docs.rs/xacro/badge.svg)](https://docs.rs/xacro)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](https://opensource.org/licenses/MIT)
[![unsafe forbidden](https://img.shields.io/badge/unsafe-forbidden-success.svg)](https://github.com/rust-secure-code/safety-dance/)
[![tests](https://github.com/deniz-hofmeister/xacro/actions/workflows/tests.yml/badge.svg?branch=master)](https://github.com/deniz-hofmeister/xacro/actions/workflows/tests.yml)

A xml preprocessor for xacro files to generate URDF files

[API reference](https://docs.rs/xacro) · [Changelog](CHANGELOG.md)

## Status

The processing core is being rewritten on `feature/core-rewrite`, so the
crate covers only part of xacro yet. See the [changelog](CHANGELOG.md) for
what is implemented so far.

## Non-Goals

The following are outside this crate's scope:

- Embedding or running a Python interpreter (`${…}` expressions are a closed, documented subset evaluated in Rust)
- ROS package lookup through ament or rospack (`$(find)` uses caller-supplied absolute package paths)
- Windows compatibility

This package is meant to be as dependency free as possible, so no Python or
ROS dependencies.

## AI-Assisted Development

This project uses AI assistance. Assisted commits carry an
`Assisted-by: <Agent>:<model>` trailer. The maintainer reviews contributions
and takes responsibility for the code. See [AGENTS.md](AGENTS.md).

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md) for the workflow and verification gate,
and [SECURITY.md](SECURITY.md) for vulnerability reporting.

## License

[MIT](LICENSE). The upstream xacro test fixtures under
`tests/fixtures/ros_xacro/` are BSD-3-Clause; see their
[license](tests/fixtures/ros_xacro/LICENSE).
