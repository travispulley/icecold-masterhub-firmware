//! The accelerometer stream: a small queue between the sensor driver, which
//! hands in every sample it reads, and the host, which asks for a stream with
//! the `81` command and takes input reports of samples.

use mh_protocol::{accel_report, AccelRequest, ACCEL_SAMPLES_PER_REPORT, REPORT_LEN};

/// The accelerometer stream of one Base.
///
/// A host starts it with `AccelRequest::Stream` and ends it with `Stop`. While
/// it is on, every sample handed to [`sample`](AccelStream::sample) is numbered
/// (16 bits, wrapping) and queued, at most 9 at a time; when more arrive than
/// the host takes, the oldest are dropped, and the number of the first sample
/// in the next report shows the gap. The stream does nothing on its own clock:
/// the caller decides how often it takes a report.
#[derive(Clone, Debug)]
pub struct AccelStream<'a> {
    /// The rates the sensor driver can run, in samples a second.
    rates: &'a [u16],
    /// The rate in use while a stream is on.
    rate: Option<u16>,
    /// The samples waiting, oldest first; the first `len` are in use.
    queue: [[i16; 3]; ACCEL_SAMPLES_PER_REPORT],
    /// How many samples wait.
    len: usize,
    /// The number of the oldest waiting sample.
    first: u16,
    /// The number the next sample will get.
    next: u16,
    /// A single sample was asked for outside a stream and has not come yet.
    once: bool,
}

impl<'a> AccelStream<'a> {
    /// A stream that is off. `rates` are the rates the sensor driver can run,
    /// in samples a second, in any order; zeros in the list are ignored.
    pub const fn new(rates: &'a [u16]) -> Self {
        AccelStream {
            rates,
            rate: None,
            queue: [[0; 3]; ACCEL_SAMPLES_PER_REPORT],
            len: 0,
            first: 0,
            next: 0,
            once: false,
        }
    }

    /// Carries out a host's request. Returns `false`, and changes nothing,
    /// when the list holds no rate above zero (a Base whose binary listed no
    /// rates does not know the command).
    ///
    /// `Stream` picks the highest listed rate not above the one asked for, or
    /// the lowest listed rate when all are above it, and starts afresh: the
    /// queue is emptied, the next sample is number 0 and a waiting `Once` is
    /// forgotten, also when a stream is already on. `Stop` ends the stream,
    /// empties the queue and forgets a waiting `Once`. `Once` changes nothing
    /// while a stream is on; otherwise the next sample is queued alone.
    pub fn request(&mut self, request: AccelRequest) -> bool {
        if self.rates.iter().all(|&r| r == 0) {
            return false;
        }
        match request {
            AccelRequest::Stop => self.stop(),
            AccelRequest::Stream { rate } => {
                self.stop();
                self.rate = self.pick(rate);
            }
            AccelRequest::Once => {
                if self.rate.is_none() {
                    self.once = true;
                }
            }
        }
        true
    }

    /// The highest listed rate above zero that is not above `wanted`; if all
    /// are above it, the lowest one.
    fn pick(&self, wanted: u16) -> Option<u16> {
        let usable = || self.rates.iter().copied().filter(|&r| r != 0);
        usable()
            .filter(|&r| r <= wanted)
            .max()
            .or_else(|| usable().min())
    }

    /// The rate in use while a stream is on, in samples a second.
    pub fn rate(&self) -> Option<u16> {
        self.rate
    }

    /// A sample from the sensor, x, y, z in counts. With a stream on it joins
    /// the queue and takes the next number; if 9 already wait, the oldest is
    /// dropped first. With no stream on, it is queued alone when a `Once`
    /// waits, and ignored otherwise.
    pub fn sample(&mut self, xyz: [i16; 3]) {
        if self.rate.is_some() {
            if self.len == ACCEL_SAMPLES_PER_REPORT {
                self.queue.copy_within(1.., 0);
                self.len -= 1;
                self.first = self.first.wrapping_add(1);
            }
            self.queue[self.len] = xyz;
            self.len += 1;
            self.next = self.next.wrapping_add(1);
        } else if self.once {
            self.once = false;
            self.queue[0] = xyz;
            self.len = 1;
            self.first = 0;
            self.next = 1;
        }
    }

    /// The input report holding every waiting sample, oldest first, or `None`
    /// when nothing waits. The queue is empty afterwards. `first` is the
    /// number of the oldest sample and `rate` the rate in use, 0 outside a
    /// stream.
    pub fn report(&mut self) -> Option<[u8; REPORT_LEN]> {
        if self.len == 0 {
            return None;
        }
        let out = accel_report(self.first, self.rate.unwrap_or(0), &self.queue[..self.len]);
        self.len = 0;
        self.first = self.next;
        Some(out)
    }

    /// Ends the stream, empties the queue and forgets a waiting `Once`.
    pub fn stop(&mut self) {
        self.rate = None;
        self.len = 0;
        self.first = 0;
        self.next = 0;
        self.once = false;
    }
}
