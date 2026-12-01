// Licensed under the Apache License, Version 2.0 or the MIT License.
// SPDX-License-Identifier: Apache-2.0 OR MIT
// Copyright Tock Contributors 2026.

use kernel::utilities::StaticRef;

use core::cell::Cell;
use kernel::ErrorCode;
use kernel::deferred_call::{DeferredCall, DeferredCallClient};
use kernel::hil::cordic::{Client, Cordic, CordicFunction};
use kernel::utilities::cells::OptionalCell;
use tock_registers_v0::interfaces::{ReadWriteable, Readable, Writeable};
use tock_registers_v0::registers::{ReadOnly, ReadWrite, WriteOnly};
use tock_registers_v0::{register_bitfields, register_structs};

const DEFAULT_PRECISION: u32 = 6;
const Q31_MAX: u32 = 0x7FFFFFFF;

const DEFAULT_SCALE: u32 = 0;
const HYPERBOLIC_SCALE: u32 = 1;
const LOG_SCALE: u32 = 1;

register_structs! {
    pub CordicRegisters {
        /// Control/status register
        (0x00 => pub csr: ReadWrite<u32, CSR::Register>),
        /// Argument register
        (0x04 => pub wdata: WriteOnly<u32, WDATA::Register>),
        /// Result register
        (0x08 => pub rdata: ReadOnly<u32, RDATA::Register>),
        (0x0C => @END),
    }
}

/// Base address for CORDIC in Secure Alias mode
pub const CORDIC_BASE: StaticRef<CordicRegisters> =
    unsafe { StaticRef::new(0x50021000 as *const CordicRegisters) };

register_bitfields![u32,
    pub CSR [
        /// Function selection
        FUNC OFFSET(0) NUMBITS(4) [],

        /// Precision
        PRECISION OFFSET(4) NUMBITS(4) [],

        /// Scaling factor
        SCALE OFFSET(8) NUMBITS(3) [],

        /// Interrupt enable
        IEN OFFSET(16) NUMBITS(1) [],

        /// DMA read enable
        DMAREN OFFSET(17) NUMBITS(1) [],

        /// DMA write enable
        DMAWEN OFFSET(18) NUMBITS(1) [],

        /// Number of results
        NRES OFFSET(19) NUMBITS(1) [],

        /// Number of arguments
        NARGS OFFSET(20) NUMBITS(1) [],

        /// Width of output data
        RESSIZE OFFSET(21) NUMBITS(1) [],

        /// Width of input data
        ARGSIZE OFFSET(22) NUMBITS(1) [],

        /// Result ready flag
        RRDY OFFSET(31) NUMBITS(1) []
    ],

    pub WDATA [
        /// Input argument
        ARG OFFSET(0) NUMBITS(32) []
    ],

    pub RDATA [
        /// Output result
        RES OFFSET(0) NUMBITS(32) []
    ]
];

#[derive(Copy, Clone, PartialEq)]
enum State {
    Idle,
    Processing,
}
pub struct CORDIC<'a> {
    registers: StaticRef<CordicRegisters>,
    client: OptionalCell<&'a dyn Client>,
    deferred_call: DeferredCall,
    state: Cell<State>,
    precision: Cell<u32>,
    current_algorithm: OptionalCell<CordicFunction>,
}

impl CORDIC<'_> {
    pub fn new(base: StaticRef<CordicRegisters>) -> Self {
        Self {
            registers: base,
            client: OptionalCell::empty(),
            deferred_call: DeferredCall::new(),
            state: Cell::new(State::Idle),
            precision: Cell::new(DEFAULT_PRECISION),
            current_algorithm: OptionalCell::empty(),
        }
    }

    pub fn set_precision(&self, precision: u32) -> Result<(), ErrorCode> {
        self.precision.set(precision);
        self.registers.csr.modify(CSR::PRECISION.val(precision));
        Ok(())
    }

    pub fn get_precision(&self) -> u32 {
        self.precision.get()
    }
}

impl<'a> Cordic<'a> for CORDIC<'a> {
    fn set_client(&self, client: &'a dyn Client) {
        self.client.set(client);
    }

    fn set_algorithm(&self, algorithm: CordicFunction) -> Result<(), ErrorCode> {
        if self.state.get() == State::Processing {
            return Err(ErrorCode::BUSY);
        }

        match algorithm {
            CordicFunction::Sine => {
                self.registers.csr.write(
                    CSR::FUNC.val(CordicFunction::Sine as u32)
                        + CSR::PRECISION.val(self.get_precision())
                        + CSR::NARGS::SET
                        + CSR::SCALE.val(DEFAULT_SCALE),
                );
            }

            CordicFunction::Cosine => {
                self.registers.csr.write(
                    CSR::FUNC.val(CordicFunction::Cosine as u32)
                        + CSR::PRECISION.val(self.get_precision())
                        + CSR::NARGS::SET
                        + CSR::SCALE.val(DEFAULT_SCALE),
                );
            }

            CordicFunction::Phase => {
                self.registers.csr.write(
                    CSR::FUNC.val(CordicFunction::Phase as u32)
                        + CSR::PRECISION.val(self.get_precision())
                        + CSR::NARGS::SET
                        + CSR::SCALE.val(DEFAULT_SCALE),
                );
            }

            CordicFunction::Modulus => {
                self.registers.csr.write(
                    CSR::FUNC.val(CordicFunction::Modulus as u32)
                        + CSR::PRECISION.val(self.get_precision())
                        + CSR::NARGS::SET
                        + CSR::SCALE.val(DEFAULT_SCALE),
                );
            }

            CordicFunction::Arctangent => {
                self.registers.csr.write(
                    CSR::FUNC.val(CordicFunction::Arctangent as u32)
                        + CSR::PRECISION.val(self.get_precision())
                        + CSR::NARGS::CLEAR
                        + CSR::SCALE.val(DEFAULT_SCALE),
                );
            }

            CordicFunction::HyperbolicCosine => {
                self.registers.csr.write(
                    CSR::FUNC.val(CordicFunction::HyperbolicCosine as u32)
                        + CSR::PRECISION.val(self.get_precision())
                        + CSR::NARGS::CLEAR
                        + CSR::SCALE.val(HYPERBOLIC_SCALE),
                );
            }

            CordicFunction::HyperbolicSine => {
                self.registers.csr.write(
                    CSR::FUNC.val(CordicFunction::HyperbolicSine as u32)
                        + CSR::PRECISION.val(self.get_precision())
                        + CSR::NARGS::CLEAR
                        + CSR::SCALE.val(HYPERBOLIC_SCALE),
                );
            }

            CordicFunction::HyperbolicArctangent => {
                self.registers.csr.write(
                    CSR::FUNC.val(CordicFunction::HyperbolicArctangent as u32)
                        + CSR::PRECISION.val(self.get_precision())
                        + CSR::NARGS::CLEAR
                        + CSR::SCALE.val(HYPERBOLIC_SCALE),
                );
            }

            CordicFunction::NaturalLogarithm => {
                self.registers.csr.write(
                    CSR::FUNC.val(CordicFunction::NaturalLogarithm as u32)
                        + CSR::PRECISION.val(self.get_precision())
                        + CSR::NARGS::CLEAR
                        + CSR::SCALE.val(LOG_SCALE),
                );
            }

            CordicFunction::SquareRoot => {
                self.registers.csr.write(
                    CSR::FUNC.val(CordicFunction::SquareRoot as u32)
                        + CSR::PRECISION.val(self.get_precision())
                        + CSR::NARGS::CLEAR
                        + CSR::SCALE.val(DEFAULT_SCALE),
                );
            }
        }

        self.current_algorithm.set(algorithm);

        Ok(())
    }

    fn set_scale(&self, scale: u32) -> Result<(), ErrorCode> {
        if self.state.get() == State::Processing {
            return Err(ErrorCode::BUSY);
        }

        self.registers.csr.modify(CSR::SCALE.val(scale));

        Ok(())
    }

    fn compute(&self, arg1: i32, arg2: Option<i32>) -> Result<(), ErrorCode> {
        if self.current_algorithm.is_none() {
            return Err(ErrorCode::RESERVE);
        }

        if self.state.get() == State::Processing {
            return Err(ErrorCode::BUSY);
        }

        self.state.set(State::Processing);

        let value = match self.current_algorithm.get() {
            Some(CordicFunction::Sine) => {
                if arg2.is_some() {
                    arg2
                } else {
                    Some(Q31_MAX as i32)
                }
            }

            Some(CordicFunction::Cosine) => {
                if arg2.is_some() {
                    arg2
                } else {
                    Some(Q31_MAX as i32)
                }
            }

            Some(CordicFunction::Phase) => arg2,

            Some(CordicFunction::Modulus) => arg2,

            Some(CordicFunction::Arctangent) => None,

            Some(CordicFunction::HyperbolicCosine) => None,

            Some(CordicFunction::HyperbolicSine) => None,

            Some(CordicFunction::HyperbolicArctangent) => None,

            Some(CordicFunction::NaturalLogarithm) => None,

            Some(CordicFunction::SquareRoot) => None,

            None => return Err(ErrorCode::RESERVE),
        };

        self.registers.wdata.set(arg1 as u32);
        if value != None {
            self.registers.wdata.set(value.unwrap() as u32);
        }

        self.deferred_call.set();

        Ok(())
    }
}

impl DeferredCallClient for CORDIC<'_> {
    fn handle_deferred_call(&self) {
        if !self.registers.csr.is_set(CSR::RRDY) {
            self.deferred_call.set();
            return;
        }

        self.state.set(State::Idle);

        self.client.map(|client| {
            let result = self.registers.rdata.get() as i32;

            match self.current_algorithm.get() {
                Some(algorithm) => {
                    client.operation_done(algorithm, Ok(result));
                }
                None => unreachable!("No algorithm has been set."),
            }
        });
    }

    fn register(&'static self) {
        self.deferred_call.register(self);
    }
}
