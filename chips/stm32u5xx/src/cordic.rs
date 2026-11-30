// Licensed under the Apache License, Version 2.0 or the MIT License.
// SPDX-License-Identifier: Apache-2.0 OR MIT
// Copyright Tock Contributors 2026.

use kernel::utilities::StaticRef;

use core::cell::Cell;
use kernel::ErrorCode;
use kernel::deferred_call::{DeferredCall, DeferredCallClient};
use kernel::hil::cordic::{Client, Cordic};
use kernel::utilities::cells::OptionalCell;
use tock_registers_v0::interfaces::{Readable, Writeable};
use tock_registers_v0::registers::{ReadOnly, ReadWrite, WriteOnly};
use tock_registers_v0::{register_bitfields, register_structs};

#[repr(u32)]
enum CordicFunction {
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
const DEFAULT_PRECISION: u32 = 6;
const Q31_MAX: u32 = 0x7FFFFFFF;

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
}

impl CORDIC<'_> {
    pub fn new(base: StaticRef<CordicRegisters>) -> Self {
        Self {
            registers: base,
            client: OptionalCell::empty(),
            deferred_call: DeferredCall::new(),
            state: Cell::new(State::Idle),
            precision: Cell::new(DEFAULT_PRECISION),
        }
    }

    pub fn set_precision(&self, precision: u32) -> Result<(), ErrorCode> {
        self.precision.set(precision);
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

    fn sin(&self, angle: i32) -> Result<(), ErrorCode> {
        if self.state.get() == State::Processing {
            return Err(ErrorCode::BUSY);
        }

        self.state.set(State::Processing);

        self.registers.csr.write(
            CSR::FUNC.val(CordicFunction::Sine as u32)
                + CSR::PRECISION.val(self.get_precision())
                + CSR::NARGS::SET,
        );
        self.registers.wdata.set(angle as u32);
        self.registers.wdata.set(Q31_MAX);

        self.deferred_call.set();

        Ok(())
    }

    fn cos(&self, angle: i32) -> Result<(), ErrorCode> {
        if self.state.get() == State::Processing {
            return Err(ErrorCode::BUSY);
        }

        self.state.set(State::Processing);

        self.registers.csr.write(
            CSR::FUNC.val(CordicFunction::Cosine as u32)
                + CSR::PRECISION.val(self.get_precision())
                + CSR::NARGS::SET,
        );
        self.registers.wdata.set(angle as u32);
        self.registers.wdata.set(Q31_MAX);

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

        let result = self.registers.rdata.get() as i32;
        self.state.set(State::Idle);

        self.client.map(|client| {
            client.operation_done(Ok(result));
        });
    }

    fn register(&'static self) {
        self.deferred_call.register(self);
    }
}
