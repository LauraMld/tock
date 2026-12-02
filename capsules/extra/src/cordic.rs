use core::cell::Cell;
use core::cmp;

use kernel::grant::{AllowRoCount, AllowRwCount, Grant, UpcallCount};
use kernel::hil::cordic::{Client, Cordic, CordicFunction};
use kernel::processbuffer::{ReadableProcessBuffer, ReadableProcessSlice};
use kernel::syscall::{CommandReturn, SyscallDriver};
use kernel::utilities::cells::NumericCellExt;
use kernel::utilities::cells::{OptionalCell, TakeCell};
use kernel::utilities::leasable_buffer::SubSliceMut;
use kernel::{ErrorCode, ProcessId};

/// Syscall driver number.
use capsules_core::driver;
pub const DRIVER_NUM: usize = driver::NUM::Cordic as usize;

mod ro_allow {
    pub const BUFFER: usize = 0;
    pub const COUNT: u8 = 1;
}

#[derive(Default)]
pub struct App {
    request: Option<(CordicFunction, usize)>,
}

pub struct CodricDriver<'a, C: Cordic<'a>> {
    cordic: &'a C,
    cordic_buffer: TakeCell<'static, [u8]>,
    grant: Grant<App, UpcallCount<1>, AllowRoCount<{ ro_allow::COUNT }>, AllowRwCount<0>>,
    current_process: OptionalCell<ProcessId>,
}

impl<'a, C: Cordic<'a>> CodricDriver<'a, C> {
    pub fn new(
        cordic: &'a C,
        cordic_buffer: &'static mut [u8],
        grant: Grant<App, UpcallCount<1>, AllowRoCount<{ ro_allow::COUNT }>, AllowRwCount<0>>,
    ) -> CodricDriver<'a, C> {
        CodricDriver {
            cordic,
            cordic_buffer: TakeCell::new(cordic_buffer),
            grant,
            current_process: OptionalCell::empty(),
        }
    }
}
