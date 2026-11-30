//! Ports of the upstream ROS 2 xacro test suite (ros/xacro at da4b384:
//! `test/test_xacro.py` and the bazel integration tests), one module per area,
//! sharing the harness in `common`.
//!
//! The ports and their fixtures under `tests/fixtures/ros_xacro/` derive from
//! upstream, which is BSD-3-Clause licensed; the notice is in
//! `tests/upstream/LICENSE`. Expected outputs and assertions are upstream's,
//! never this crate's output. Most ports fail until the feature they cover
//! lands. Each module's header names the upstream tests it does not port or
//! drops, and the ones it translates, with the reason.

mod common;

mod args;
mod bazel;
mod conditionals;
mod document;
mod element;
mod expressions;
mod functions;
mod includes;
mod macros;
mod match_xml;
mod messages;
mod pr2;
mod properties;
mod yaml;
