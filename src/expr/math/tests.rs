//! Tests of the `math` functions. Expected values follow Python's
//! documented `math` semantics; the libm results are pinned bit for bit.

use super::{Function, call, to_int};
use crate::expr::{ExprError, Finite, Value, value::Seq};
use std::{f64::consts::PI, rc::Rc};

/// A float value.
fn float(x: f64) -> Value {
    Value::Float(Finite::new(x).unwrap())
}

/// An int value.
fn int(n: i64) -> Value {
    Value::Int(n)
}

/// A list value.
fn list(items: Vec<Value>) -> Value {
    Value::List(Rc::new(Seq::new(items).unwrap()), false)
}

/// A tuple value.
fn tuple(items: Vec<Value>) -> Value {
    Value::Tuple(Rc::new(Seq::new(items).unwrap()))
}

/// `function(args…)`.
fn math(
    function: Function,
    args: &[Value],
) -> Result<Value, ExprError> {
    call(function, args, &[])
}

/// The float `function(args…)` returns, as bits.
fn bits(
    function: Function,
    args: &[Value],
) -> u64 {
    match math(function, args) {
        Ok(Value::Float(x)) => x.get().to_bits(),
        other => panic!("{function:?}{args:?} = {other:?}"),
    }
}

/// The float `function(args…)` returns.
fn real(
    function: Function,
    args: &[Value],
) -> f64 {
    f64::from_bits(bits(function, args))
}

/// 2 to the power `exponent`.
fn power_of_two(exponent: i32) -> f64 {
    libm::scalbn(1.0, exponent)
}

/// The error of an argument outside the domain of `function`.
fn domain(function: Function) -> Result<Value, ExprError> {
    Err(ExprError::Domain {
        function: function.name(),
    })
}

#[test]
fn libm_results_are_pinned_bit_for_bit() {
    // libm 0.2.16. A libm upgrade that moves one of these bits changes
    // documents' output; CPython on glibc agrees on all of them except
    // `exp(1)`, which it rounds correctly to 2.718281828459045.
    assert_eq!(bits(Function::Sin, &[float(PI)]), 0x3ca1_a626_3314_5c07);
    assert_eq!(
        bits(Function::Cos, &[float(PI / 3.0)]),
        0x3fe0_0000_0000_0001
    );
    assert_eq!(bits(Function::Exp, &[int(1)]), 0x4005_bf0a_8b14_576a);
    assert_eq!(
        bits(Function::Atan2, &[int(1), int(1)]),
        0x3fe9_21fb_5444_2d18
    );
    assert_eq!(
        bits(Function::Log, &[int(10), int(2)]),
        0x400a_934f_0979_a372
    );
    // `x**2` equals the correctly rounded `x*x`.
    let x = 2.759;
    assert_eq!(bits(Function::Pow, &[float(x), int(2)]), (x * x).to_bits());
}

#[test]
fn radians_and_degrees_are_one_exact_product() {
    // `-180 * (pi / 180)` rounds to exactly `-pi`.
    assert_eq!(bits(Function::Radians, &[int(-180)]), (-PI).to_bits());
    assert_eq!(real(Function::Degrees, &[float(PI)]), 180.0);
    assert_eq!(
        real(Function::Degrees, &[float(1.0)]),
        57.295_779_513_082_32
    );
}

#[test]
fn rounding_functions_return_ints() {
    assert_eq!(math(Function::Floor, &[float(-0.5)]), Ok(int(-1)));
    assert_eq!(math(Function::Ceil, &[float(0.5)]), Ok(int(1)));
    assert_eq!(math(Function::Trunc, &[float(-1.5)]), Ok(int(-1)));
    assert_eq!(math(Function::Floor, &[int(7)]), Ok(int(7)));
    assert_eq!(math(Function::Ceil, &[Value::Bool(true)]), Ok(int(1)));
    assert_eq!(
        math(Function::Floor, &[float(1e19)]),
        Err(ExprError::Overflow)
    );
    assert_eq!(
        math(Function::Floor, &[float(-9_223_372_036_854_775_808.0)]),
        Ok(int(i64::MIN))
    );
    assert_eq!(
        to_int(9_223_372_036_854_774_784.0),
        Ok(9_223_372_036_854_774_784)
    );
    assert_eq!(to_int(-0.9), Ok(0));
}

#[test]
fn remainders_follow_c_and_ieee() {
    // `fmod` takes the sign of `x`, `remainder` the nearest multiple.
    assert_eq!(real(Function::Fmod, &[int(-7), int(2)]), -1.0);
    assert_eq!(real(Function::Fmod, &[int(7), int(-2)]), 1.0);
    assert_eq!(real(Function::Remainder, &[int(5), int(2)]), 1.0);
    assert_eq!(real(Function::Remainder, &[int(7), int(2)]), -1.0);
    assert_eq!(
        math(Function::Fmod, &[int(1), int(0)]),
        domain(Function::Fmod)
    );
    assert_eq!(
        math(Function::Remainder, &[int(1), float(0.0)]),
        domain(Function::Remainder)
    );
}

#[test]
fn decompositions_return_tuples() {
    assert_eq!(
        math(Function::Frexp, &[int(8)]),
        Ok(tuple(vec![float(0.5), int(4)]))
    );
    assert_eq!(
        math(Function::Frexp, &[int(0)]),
        Ok(tuple(vec![float(0.0), int(0)]))
    );
    assert_eq!(
        math(Function::Modf, &[float(-3.5)]),
        Ok(tuple(vec![float(-0.5), float(-3.0)]))
    );
    // The fraction of a negative integral float is a negative zero.
    let Ok(Value::Tuple(parts)) = math(Function::Modf, &[float(-3.0)]) else {
        panic!("modf");
    };
    let Value::Float(fraction) = &parts.items()[0] else {
        panic!("modf fraction");
    };
    assert_eq!(fraction.get().to_bits(), (-0.0_f64).to_bits());
    assert_eq!(real(Function::Ldexp, &[float(0.5), int(4)]), 8.0);
    // 2⁻¹⁰⁷⁵ is halfway between zero and the least subnormal: ties to even.
    assert_eq!(real(Function::Ldexp, &[int(1), int(-1075)]), 0.0);
    assert_eq!(
        math(Function::Ldexp, &[int(1), int(1024)]),
        Err(ExprError::Overflow)
    );
    assert!(matches!(
        math(Function::Ldexp, &[int(1), float(2.0)]),
        Err(ExprError::TypeMismatch { .. })
    ));
}

#[test]
fn nextafter_and_ulp_step_through_the_floats() {
    assert_eq!(
        real(Function::Nextafter, &[int(1), int(2)]),
        1.000_000_000_000_000_2
    );
    assert_eq!(real(Function::Nextafter, &[int(0), int(-1)]), -5e-324);
    assert_eq!(real(Function::Nextafter, &[int(3), int(3)]), 3.0);
    // Stepping onto zero keeps the sign of the start.
    assert_eq!(
        bits(Function::Nextafter, &[float(5e-324), int(-1)]),
        0.0_f64.to_bits()
    );
    assert_eq!(
        bits(Function::Nextafter, &[float(-5e-324), int(1)]),
        (-0.0_f64).to_bits()
    );
    let steps = |n: i64| call(Function::Nextafter, &[int(1), int(2)], &[("steps", int(n))]);
    assert_eq!(steps(0), Ok(float(1.0)));
    assert_eq!(steps(2), Ok(float(1.000_000_000_000_000_4)));
    assert_eq!(steps(i64::MAX), Ok(float(2.0)));
    assert_eq!(steps(-1), domain(Function::Nextafter));
    assert_eq!(real(Function::Ulp, &[int(1)]), f64::EPSILON);
    assert_eq!(real(Function::Ulp, &[float(-1.0)]), f64::EPSILON);
    assert_eq!(real(Function::Ulp, &[int(0)]), 5e-324);
    assert_eq!(real(Function::Ulp, &[float(f64::MAX)]), power_of_two(971));
}

#[test]
fn fsum_rounds_the_exact_sum_once() {
    let tenths = list(vec![float(0.1); 10]);
    assert_eq!(real(Function::Fsum, &[tenths]), 1.0);
    let cancelling = list(vec![float(1e100), float(1.0), float(-1e100)]);
    assert_eq!(real(Function::Fsum, &[cancelling]), 1.0);
    assert_eq!(real(Function::Fsum, &[list(vec![])]), 0.0);
    // An exactly zero sum is a positive zero, as in Python.
    let zeros = list(vec![float(-0.0), float(-0.0)]);
    assert_eq!(real(Function::Fsum, &[zeros]).to_bits(), 0.0_f64.to_bits());
    // A tie rounds to even; anything beyond it rounds up.
    let half = power_of_two(-53);
    let tie = list(vec![float(1.0), float(half)]);
    assert_eq!(real(Function::Fsum, &[tie]), 1.0);
    let beyond = list(vec![float(1.0), float(half), float(power_of_two(-105))]);
    assert_eq!(real(Function::Fsum, &[beyond]), 1.000_000_000_000_000_2);
    // Subnormals sum exactly.
    let tiny = list(vec![float(5e-324), float(5e-324), int(0)]);
    assert_eq!(real(Function::Fsum, &[tiny]), 1e-323);
    let negative = tuple(vec![float(-0.5), Value::Bool(true), int(-2)]);
    assert_eq!(real(Function::Fsum, &[negative]), -1.5);
    let overflowing = list(vec![float(f64::MAX), float(f64::MAX)]);
    assert_eq!(
        math(Function::Fsum, &[overflowing]),
        Err(ExprError::Overflow)
    );
    assert!(matches!(
        math(Function::Fsum, &[list(vec![Value::Str("1".into())])]),
        Err(ExprError::TypeMismatch { .. })
    ));
}

#[test]
fn isclose_compares_with_relative_and_absolute_tolerances() {
    let isclose =
        |a: Value, b: Value, keywords: &[(&str, Value)]| call(Function::Isclose, &[a, b], keywords);
    assert_eq!(
        isclose(int(1), float(1.0 + 1e-10), &[]),
        Ok(Value::Bool(true))
    );
    assert_eq!(isclose(int(1), float(1.1), &[]), Ok(Value::Bool(false)));
    assert_eq!(
        isclose(int(0), float(1e-10), &[("abs_tol", float(1e-9))]),
        Ok(Value::Bool(true))
    );
    assert_eq!(
        isclose(int(1), float(1.1), &[("rel_tol", float(0.2))]),
        Ok(Value::Bool(true))
    );
    assert_eq!(
        isclose(int(1), int(2), &[("rel_tol", float(-1.0))]),
        domain(Function::Isclose)
    );
    assert!(matches!(
        isclose(int(1), int(2), &[("tol", int(1))]),
        Err(ExprError::TypeMismatch { .. })
    ));
}

#[test]
fn integer_functions_take_ints_and_check_overflow() {
    assert_eq!(math(Function::Comb, &[int(5), int(2)]), Ok(int(10)));
    assert_eq!(math(Function::Comb, &[int(2), int(5)]), Ok(int(0)));
    assert_eq!(
        math(Function::Comb, &[int(66), int(33)]),
        Ok(int(7_219_428_434_016_265_740))
    );
    assert_eq!(
        math(Function::Comb, &[int(67), int(33)]),
        Err(ExprError::Overflow)
    );
    assert_eq!(
        math(Function::Comb, &[int(i64::MAX), int(i64::MAX - 1)]),
        Ok(int(i64::MAX))
    );
    assert_eq!(
        math(Function::Comb, &[int(-1), int(0)]),
        domain(Function::Comb)
    );
    assert_eq!(math(Function::Perm, &[int(5), int(2)]), Ok(int(20)));
    assert_eq!(math(Function::Perm, &[int(5)]), Ok(int(120)));
    assert_eq!(math(Function::Perm, &[int(5), Value::None]), Ok(int(120)));
    assert_eq!(math(Function::Gcd, &[int(12), int(-18)]), Ok(int(6)));
    assert_eq!(math(Function::Gcd, &[]), Ok(int(0)));
    assert_eq!(
        math(Function::Gcd, &[int(i64::MIN)]),
        Err(ExprError::Overflow)
    );
    assert_eq!(math(Function::Lcm, &[int(4), int(6)]), Ok(int(12)));
    assert_eq!(math(Function::Lcm, &[]), Ok(int(1)));
    assert_eq!(math(Function::Lcm, &[int(0), int(5)]), Ok(int(0)));
    assert_eq!(math(Function::Isqrt, &[int(17)]), Ok(int(4)));
    assert_eq!(
        math(Function::Isqrt, &[int(i64::MAX)]),
        Ok(int(3_037_000_499))
    );
    assert_eq!(math(Function::Isqrt, &[int(-1)]), domain(Function::Isqrt));
    assert_eq!(
        math(Function::Factorial, &[int(20)]),
        Ok(int(2_432_902_008_176_640_000))
    );
    assert_eq!(
        math(Function::Factorial, &[int(21)]),
        Err(ExprError::Overflow)
    );
    assert_eq!(
        math(Function::Factorial, &[int(-1)]),
        domain(Function::Factorial)
    );
    for function in [Function::Factorial, Function::Isqrt] {
        assert!(
            matches!(
                math(function, &[float(5.0)]),
                Err(ExprError::TypeMismatch { .. })
            ),
            "{function:?}"
        );
    }
}

#[test]
fn arguments_outside_the_domain_are_errors() {
    for (function, args) in [
        (Function::Sqrt, vec![int(-1)]),
        (Function::Log, vec![int(0)]),
        (Function::Log, vec![int(2), int(-1)]),
        (Function::Log2, vec![float(-1.0)]),
        (Function::Log10, vec![int(0)]),
        (Function::Log1p, vec![int(-1)]),
        (Function::Asin, vec![int(2)]),
        (Function::Acos, vec![float(-1.5)]),
        (Function::Acosh, vec![float(0.5)]),
        (Function::Atanh, vec![int(1)]),
        (Function::Gamma, vec![int(0)]),
        (Function::Gamma, vec![int(-2)]),
        (Function::Lgamma, vec![int(0)]),
        (Function::Pow, vec![int(0), int(-1)]),
        (Function::Pow, vec![int(-8), float(1.0 / 3.0)]),
    ] {
        assert_eq!(
            math(function, &args),
            domain(function),
            "{function:?}{args:?}"
        );
    }
    assert_eq!(
        math(Function::Log, &[int(2), int(1)]),
        Err(ExprError::DivisionByZero)
    );
}

#[test]
fn results_beyond_the_floats_overflow() {
    for (function, x) in [
        (Function::Exp, 1000.0),
        (Function::Exp2, 1024.0),
        (Function::Expm1, 710.0),
        (Function::Cosh, 1000.0),
        (Function::Sinh, -1000.0),
        (Function::Gamma, 200.0),
        (Function::Lgamma, 1e306),
        (Function::Degrees, 1e307),
    ] {
        assert_eq!(
            math(function, &[float(x)]),
            Err(ExprError::Overflow),
            "{function:?}"
        );
    }
    assert_eq!(
        math(Function::Pow, &[int(10), int(400)]),
        Err(ExprError::Overflow)
    );
    // An int beyond 2⁵³ has no exact float.
    assert_eq!(
        math(Function::Sin, &[int((1 << 53) + 1)]),
        Err(ExprError::Overflow)
    );
}

#[test]
fn exact_functions_give_the_correctly_rounded_result() {
    assert_eq!(real(Function::Sqrt, &[int(2)]), std::f64::consts::SQRT_2);
    assert_eq!(real(Function::Fabs, &[int(-3)]), 3.0);
    assert_eq!(real(Function::Copysign, &[int(3), float(-0.0)]), -3.0);
    assert_eq!(math(Function::Isfinite, &[int(1)]), Ok(Value::Bool(true)));
    assert_eq!(
        math(Function::Isinf, &[float(1e308)]),
        Ok(Value::Bool(false))
    );
    assert_eq!(math(Function::Isnan, &[int(0)]), Ok(Value::Bool(false)));
    assert_eq!(real(Function::Gamma, &[int(5)]), 24.0);
}

#[test]
fn hypot_and_dist_measure_euclidean_lengths() {
    assert_eq!(real(Function::Hypot, &[int(3), int(4)]), 5.0);
    assert_eq!(real(Function::Hypot, &[]), 0.0);
    assert_eq!(real(Function::Hypot, &[int(-2)]), 2.0);
    assert_eq!(real(Function::Hypot, &[int(1), int(2), int(2)]), 3.0);
    assert_eq!(
        math(Function::Hypot, &[float(f64::MAX), float(f64::MAX), int(0)]),
        Err(ExprError::Overflow)
    );
    // Correctly rounded: the exact norms are 1.40414279900585604684… and
    // 1.95868782607132161455…, nearer the larger of their neighbours.
    assert_eq!(
        real(Function::Hypot, &[float(-0.476), float(-1.321)]),
        1.404_142_799_005_856_1
    );
    assert_eq!(
        real(
            Function::Hypot,
            &[float(-0.123), float(0.105), float(-1.952)]
        ),
        1.958_687_826_071_321_6
    );
    // Within half a gap above the largest float, then beyond it.
    assert_eq!(
        real(Function::Hypot, &[float(f64::MAX), float(1e300), int(0)]),
        f64::MAX
    );
    assert_eq!(
        math(Function::Hypot, &[float(f64::MAX), float(1e304)]),
        Err(ExprError::Overflow)
    );
    // √2 times the smallest subnormal rounds to it.
    assert_eq!(
        real(Function::Hypot, &[float(5e-324), float(-5e-324)]),
        5e-324
    );
    let point = |x: i64, y: i64| tuple(vec![int(x), int(y)]);
    assert_eq!(real(Function::Dist, &[point(0, 0), point(3, 4)]), 5.0);
    assert_eq!(
        math(Function::Dist, &[list(vec![int(1)]), point(1, 2)]),
        domain(Function::Dist)
    );
}

#[test]
fn prod_and_sumprod_keep_ints() {
    let numbers = list(vec![int(2), int(3)]);
    assert_eq!(
        call(
            Function::Prod,
            std::slice::from_ref(&numbers),
            &[("start", int(2))]
        ),
        Ok(int(12))
    );
    assert_eq!(
        math(Function::Prod, &[list(vec![float(1.5), int(2)])]),
        Ok(float(3.0))
    );
    assert_eq!(
        math(
            Function::Sumprod,
            &[numbers, list(vec![int(4), Value::Bool(true)])]
        ),
        Ok(int(11))
    );
    let cancelling = list(vec![float(1e100), int(1), float(-1e100)]);
    assert_eq!(
        real(Function::Sumprod, &[cancelling, list(vec![int(1); 3])]),
        1.0
    );
    assert_eq!(
        math(Function::Sumprod, &[list(vec![int(1)]), list(vec![])]),
        domain(Function::Sumprod)
    );
}

#[test]
fn wrong_arguments_are_type_errors() {
    for (function, args, keywords) in [
        (Function::Sin, vec![], vec![]),
        (Function::Sin, vec![int(1), int(2)], vec![]),
        (Function::Atan2, vec![int(1)], vec![]),
        (Function::Sin, vec![Value::Str("1".into())], vec![]),
        (Function::Sin, vec![int(1)], vec![("x", int(1))]),
    ] {
        assert!(
            matches!(
                call(function, &args, &keywords),
                Err(ExprError::TypeMismatch { .. })
            ),
            "{function:?}{args:?}"
        );
    }
}
