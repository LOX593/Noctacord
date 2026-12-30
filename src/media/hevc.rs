//! Synchronous Windows HEVC MFT, confined to the existing media worker thread.
//! Annex B in, NV12 out; playback clock, AAC, seeking and frame budgets stay in Engine.
use crate::voice::video::codec::I420;
use std::mem::ManuallyDrop;
use windows::Win32::Media::MediaFoundation::*;
use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx, CoTaskMemFree, CoUninitialize};

struct Runtime(bool);
impl Runtime {
    fn start() -> windows::core::Result<Self> {
        // SAFETY: paired per-thread COM/MF lifetime; no objects escape this worker.
        unsafe {
            CoInitializeEx(None, COINIT_MULTITHREADED).ok()?;
            if let Err(e) = MFStartup(MF_VERSION, MFSTARTUP_NOSOCKET) {
                CoUninitialize();
                return Err(e);
            }
        }
        Ok(Self(true))
    }
}
impl Drop for Runtime {
    fn drop(&mut self) {
        if self.0 {
            unsafe {
                let _ = MFShutdown();
                CoUninitialize();
            }
        }
    }
}

pub(super) struct Hevc {
    transform: IMFTransform,
    size: (u32, u32),
    stride: usize,
    coded_height: usize,
    picture: I420,
    // Last: COM/MF outlive the transform and its buffers.
    _runtime: Runtime,
}

impl Hevc {
    pub fn new(size: (u32, u32)) -> Result<Self, super::Fail> {
        Self::open(size).map_err(|e| {
            eprintln!("media: HEVC decoder unavailable: {e}");
            super::Fail::HevcUnavailable
        })
    }

    fn open(size: (u32, u32)) -> windows::core::Result<Self> {
        let runtime = Runtime::start()?;
        let input = MFT_REGISTER_TYPE_INFO { guidMajorType: MFMediaType_Video, guidSubtype: MFVideoFormat_HEVC };
        let (mut list, mut count) = (std::ptr::null_mut(), 0);
        // SAFETY: owned MF enumeration array; entries moved out, array freed once.
        let activations: Vec<IMFActivate> = unsafe {
            MFTEnumEx(MFT_CATEGORY_VIDEO_DECODER, MFT_ENUM_FLAG_SYNCMFT | MFT_ENUM_FLAG_LOCALMFT | MFT_ENUM_FLAG_SORTANDFILTER, Some(&input), None, &mut list, &mut count)?;
            if list.is_null() {
                Vec::new()
            } else {
                let result = std::slice::from_raw_parts_mut(list, count as usize).iter_mut().filter_map(Option::take).collect();
                CoTaskMemFree(Some(list.cast()));
                result
            }
        };
        for activation in activations {
            let result = unsafe {
                (|| -> windows::core::Result<IMFTransform> {
                    let mft: IMFTransform = activation.ActivateObject()?;
                    let mt = MFCreateMediaType()?;
                    mt.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)?;
                    mt.SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_HEVC)?;
                    mt.SetUINT64(&MF_MT_FRAME_SIZE, u64::from(size.0) << 32 | u64::from(size.1))?;
                    mt.SetUINT32(&MF_MT_MPEG2_PROFILE, 1)?;
                    mft.SetInputType(0, &mt, 0)?;
                    Ok(mft)
                })()
            };
            if let Ok(transform) = result {
                let mut out = Self { transform, size, stride: size.0 as usize, coded_height: size.1 as usize, picture: I420::new(size.0, size.1), _runtime: runtime };
                out.output_type()?;
                unsafe {
                    out.transform.ProcessMessage(MFT_MESSAGE_NOTIFY_BEGIN_STREAMING, 0)?;
                    out.transform.ProcessMessage(MFT_MESSAGE_NOTIFY_START_OF_STREAM, 0)?;
                }
                return Ok(out);
            }
        }
        Err(windows::core::Error::from_hresult(MF_E_TOPO_CODEC_NOT_FOUND))
    }

    fn output_type(&mut self) -> windows::core::Result<()> {
        unsafe {
            for index in 0..64 {
                let mt = self.transform.GetOutputAvailableType(0, index)?;
                if mt.GetGUID(&MF_MT_SUBTYPE)? != MFVideoFormat_NV12 {
                    continue;
                }
                let size = mt.GetUINT64(&MF_MT_FRAME_SIZE)?;
                let (cw, ch) = ((size >> 32) as u32, size as u32);
                // HEVC output includes coded padding (1080 visible rows -> 1088 coded rows).
                if cw < self.size.0 || ch < self.size.1 || cw - self.size.0 >= 64 || ch - self.size.1 >= 64 || cw % 2 != 0 || ch % 2 != 0 {
                    return Err(windows::core::Error::from_hresult(MF_E_INVALIDMEDIATYPE));
                }
                self.stride = mt.GetUINT32(&MF_MT_DEFAULT_STRIDE).unwrap_or(cw) as usize;
                self.coded_height = ch as usize;
                self.transform.SetOutputType(0, &mt, 0)?;
                return Ok(());
            }
        }
        Err(windows::core::Error::from_hresult(MF_E_INVALIDMEDIATYPE))
    }

    pub fn reset(&mut self) -> windows::core::Result<()> {
        unsafe {
            self.transform.ProcessMessage(MFT_MESSAGE_COMMAND_FLUSH, 0)?;
            self.transform.ProcessMessage(MFT_MESSAGE_NOTIFY_START_OF_STREAM, 0)
        }
    }

    pub fn feed(&mut self, annexb: &[u8], pts: i64, duration: u64, timescale: u64) -> windows::core::Result<()> {
        unsafe {
            let sample = MFCreateSample()?;
            let buffer = MFCreateMemoryBuffer(annexb.len().try_into().map_err(|_| windows::core::Error::from_hresult(MF_E_BUFFERTOOSMALL))?)?;
            let mut ptr = std::ptr::null_mut();
            buffer.Lock(&mut ptr, None, None)?;
            std::ptr::copy_nonoverlapping(annexb.as_ptr(), ptr, annexb.len());
            buffer.Unlock()?;
            buffer.SetCurrentLength(annexb.len() as u32)?;
            sample.AddBuffer(&buffer)?;
            sample.SetSampleTime((i128::from(pts) * 10_000_000 / i128::from(timescale)) as i64)?;
            sample.SetSampleDuration((u128::from(duration) * 10_000_000 / u128::from(timescale)) as i64)?;
            self.transform.ProcessInput(0, &sample, 0)
        }
    }

    pub fn drain(&mut self) -> windows::core::Result<()> {
        unsafe {
            self.transform.ProcessMessage(MFT_MESSAGE_NOTIFY_END_OF_STREAM, 0)?;
            self.transform.ProcessMessage(MFT_MESSAGE_COMMAND_DRAIN, 0)
        }
    }

    pub fn receive(&mut self) -> windows::core::Result<Option<&I420>> {
        // SAFETY: MF owns returned samples; ManuallyDrop fields are always taken, including on errors.
        unsafe {
            for _ in 0..4 {
                let info = self.transform.GetOutputStreamInfo(0)?;
                let sample = if info.dwFlags & MFT_OUTPUT_STREAM_PROVIDES_SAMPLES.0 as u32 != 0 {
                    None
                } else {
                    let sample = MFCreateSample()?;
                    sample.AddBuffer(&MFCreateMemoryBuffer(info.cbSize.max(self.size.0 * self.size.1 * 3 / 2))?)?;
                    Some(sample)
                };
                let mut output = [MFT_OUTPUT_DATA_BUFFER { pSample: ManuallyDrop::new(sample), ..Default::default() }];
                let result = self.transform.ProcessOutput(0, &mut output, &mut 0);
                let sample = ManuallyDrop::take(&mut output[0].pSample);
                drop(ManuallyDrop::take(&mut output[0].pEvents));
                if let Err(e) = result {
                    if e.code() == MF_E_TRANSFORM_NEED_MORE_INPUT {
                        return Ok(None);
                    }
                    if e.code() == MF_E_TRANSFORM_STREAM_CHANGE {
                        self.output_type()?;
                        continue;
                    }
                    return Err(e);
                }
                let Some(sample) = sample else { return Ok(None) };
                let buffer = sample.ConvertToContiguousBuffer()?;
                let (mut ptr, mut len) = (std::ptr::null_mut(), 0);
                buffer.Lock(&mut ptr, None, Some(&mut len))?;
                let needed = self.stride.checked_mul(self.coded_height * 3 / 2);
                let valid = !ptr.is_null() && self.stride >= self.size.0 as usize && needed.is_some_and(|n| n <= len as usize);
                if valid {
                    let data = std::slice::from_raw_parts(ptr, len as usize);
                    let (w, h) = (self.size.0 as usize, self.size.1 as usize);
                    let (y, u, v) = self.picture.planes_mut();
                    for row in 0..h {
                        y[row * w..(row + 1) * w].copy_from_slice(&data[row * self.stride..row * self.stride + w]);
                    }
                    for row in 0..h / 2 {
                        let start = self.stride * (self.coded_height + row);
                        for col in 0..w / 2 {
                            u[row * w / 2 + col] = data[start + col * 2];
                            v[row * w / 2 + col] = data[start + col * 2 + 1];
                        }
                    }
                }
                buffer.Unlock()?;
                if !valid {
                    return Err(windows::core::Error::from_hresult(MF_E_BUFFERTOOSMALL));
                }
                return Ok(Some(&self.picture));
            }
        }
        Err(windows::core::Error::from_hresult(MF_E_INVALIDMEDIATYPE))
    }
}
