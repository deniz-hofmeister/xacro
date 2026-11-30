//! Ports of the upstream ROS 2 xacro test suite (ros/xacro, `test/test_xacro.py`
//! at da4b384), one module per area, sharing the harness in `common`.
//!
//! The ports and their fixtures under `tests/fixtures/ros_xacro/` derive from
//! upstream, which is BSD-3-Clause licensed; the notice is in
//! `tests/upstream/LICENSE`. Expected outputs and assertions are upstream's,
//! never this crate's output. Most ports fail until the feature they cover
//! lands.

mod common;

mod args;
mod conditionals;
mod document;
mod expressions;
mod includes;
mod macros;
mod match_xml;
mod pr2;
mod properties;
