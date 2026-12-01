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
                        + CSR::NARGS::SET,
                );
            }

            CordicFunction::Cosine => {
                self.registers.csr.write(
                    CSR::FUNC.val(CordicFunction::Cosine as u32)
                        + CSR::PRECISION.val(self.get_precision())
                        + CSR::NARGS::SET,
                );
            }

            _ => return Err(ErrorCode::NOSUPPORT),
        }

        self.current_algorithm.set(algorithm);

        Ok(())
    }

    fn compute(&self, angle: i32) -> Result<(), ErrorCode> {
        if self.current_algorithm.is_none() {
            return Err(ErrorCode::RESERVE);
        }

        if self.state.get() == State::Processing {
            return Err(ErrorCode::BUSY);
        }

        self.state.set(State::Processing);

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
