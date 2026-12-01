// Licensed under the Apache License, Version 2.0 or the MIT License.
// SPDX-License-Identifier: Apache-2.0 OR MIT
// Copyright Tock Contributors 2026.

use crate::ErrorCode;

#[derive(Copy, Clone, PartialEq, Debug)]
#[repr(u32)]
pub enum CordicFunction {
    Cosine = 0,
    Sine = 1,
    Phase = 2,
    Modulus = 3,
    Arctangent = 4,
    HyperbolicCosine = 5,
    HyperbolicSine = 6,
    HyperbolicArctangent = 7,
    NaturalLogarithm = 8,
    SquareRoot = 9,
}
pub trait Client {
    fn operation_done(&self, operation: CordicFunction, result: Result<i32, ErrorCode>);
}
pub trait Cordic<'a> {
    fn set_client(&self, client: &'a dyn Client);
    fn set_algorithm(&self, algorithm: CordicFunction) -> Result<(), ErrorCode>;
    fn set_scale(&self, scale: u32) -> Result<(), ErrorCode>;
    fn compute(&self, arg1: i32, arg2: Option<i32>) -> Result<(), ErrorCode>;
}
