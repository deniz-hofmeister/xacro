//! Tests of values and their operations.

use super::{Arith, Dict, ExprError, Finite, Seq, Value, arith, exact_f64, floor_mod};
use std::rc::Rc;

fn float(value: f64) -> Value {
    Value::Float(Finite::new(value).unwrap())
}

#[test]
fn only_finite_floats_can_be_built() {
    assert_eq!(Finite::new(1.5).map(Finite::get), Some(1.5));
    assert_eq!(
        Finite::new(-0.0).map(|x| x.get().to_bits()),
        Some((-0.0_f64).to_bits())
    );
    for value in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        assert_eq!(Finite::new(value), None, "{value}");
    }
}

#[test]
fn ints_convert_to_floats_exactly_up_to_two_to_the_53() {
    let limit = 1_i64 << 53;
    assert_eq!(exact_f64(limit), Ok(9_007_199_254_740_992.0));
    assert_eq!(exact_f64(-limit), Ok(-9_007_199_254_740_992.0));
    assert_eq!(exact_f64(limit - 1), Ok(9_007_199_254_740_991.0));
    assert_eq!(exact_f64(0x1_2345_6789), Ok(4_886_718_345.0));
    assert_eq!(exact_f64(limit + 1), Err(ExprError::Overflow));
    assert_eq!(exact_f64(i64::MIN), Err(ExprError::Overflow));
}

#[test]
fn float_modulo_takes_the_sign_of_the_divisor() {
    assert_eq!(floor_mod(-7.0, 2.0), 1.0);
    assert_eq!(floor_mod(7.0, -2.0), -1.0);
    assert_eq!(floor_mod(-4.0, 2.0).to_bits(), 0.0_f64.to_bits());
    assert_eq!(floor_mod(4.0, -2.0).to_bits(), (-0.0_f64).to_bits());
    assert_eq!(floor_mod(-1e-300, 1.0), 1.0);
}

#[test]
fn truth_follows_python() {
    for (value, truth) in [
        (Value::None, false),
        (Value::Bool(true), true),
        (Value::Bool(false), false),
        (Value::Int(0), false),
        (Value::Int(-1), true),
        (float(0.0), false),
        (float(-0.0), false),
        (float(1e-300), true),
        (Value::Str("".into()), false),
        (Value::Str("0".into()), true),
        (
            Value::List(Rc::new(Seq::new(vec![]).unwrap()), false),
            false,
        ),
        (
            Value::Tuple(Rc::new(Seq::new(vec![Value::None]).unwrap())),
            true,
        ),
        (
            Value::Dict(Rc::new(Dict::new(vec![], &mut || Ok(())).unwrap()), false),
            false,
        ),
    ] {
        assert_eq!(value.truth(), Ok(truth), "{value:?}");
    }
}

#[test]
fn a_type_mismatch_names_the_operation_and_the_types() {
    assert_eq!(
        arith(Arith::Add, &Value::Str("a".into()), &Value::Int(1)),
        Err(ExprError::TypeMismatch {
            detail: "+ on str and int".into()
        })
    );
    assert_eq!(
        arith(Arith::Pow, &Value::Bool(true), &Value::None),
        Err(ExprError::TypeMismatch {
            detail: "** on bool and NoneType".into()
        })
    );
}

#[test]
fn mixed_int_and_float_arithmetic_gives_a_float() {
    assert_eq!(
        arith(Arith::Add, &Value::Int(1), &float(0.5)),
        Ok(float(1.5))
    );
    assert_eq!(
        arith(Arith::Mul, &float(0.5), &Value::Int(4)),
        Ok(float(2.0))
    );
    assert_eq!(
        arith(Arith::Pow, &Value::Int(2), &float(2.0)),
        Ok(float(4.0))
    );
}

#[test]
fn scalar_keys_are_found_without_steps_and_tuple_keys_take_steps() {
    // A dict of 100,002 keys of every scalar kind: a pairwise comparison
    // of keys, which once made building it quadratic, would take steps.
    let mut keys = vec![Value::None, Value::Bool(false), Value::Bool(true)];
    for i in 2..33_335_i32 {
        keys.push(Value::Int(i.into()));
        keys.push(float(f64::from(i) + 0.5));
        keys.push(Value::Str(i.to_string().into()));
    }
    let entries: Vec<(Value, Value)> = keys.into_iter().map(|key| (key, Value::None)).collect();
    assert_eq!(entries.len(), 100_002);
    let mut steps = 0;
    let dict = Dict::new(entries, &mut || {
        steps += 1;
        Ok(())
    })
    .unwrap();
    for key in [float(2.0), Value::Int(1), Value::Str("33333".into())] {
        assert_ne!(
            dict.get(&key, &mut || {
                steps += 1;
                Ok(())
            }),
            Ok(None),
            "{key:?}"
        );
    }
    assert_eq!(steps, 0);
    let tuple = |n| Value::Tuple(Rc::new(Seq::new(vec![Value::Int(n)]).unwrap()));
    Dict::new(
        vec![(tuple(1), Value::None), (tuple(2), Value::None)],
        &mut || {
            steps += 1;
            Ok(())
        },
    )
    .unwrap();
    assert_ne!(steps, 0);
}
