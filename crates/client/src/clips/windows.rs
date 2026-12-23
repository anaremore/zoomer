//! The encoder that Windows has. Some editions come without it, so it is looked for while the
//! game runs: linked as usual, the game would not even start there.

use std::{ffi::c_void, mem::transmute, os::windows::ffi::OsStrExt, path::Path, ptr::null_mut};

use windows::{
    Win32::{
        Media::MediaFoundation::*,
        System::{
            Com::{COINIT_MULTITHREADED, CoInitializeEx},
            LibraryLoader::{GetProcAddress, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW},
        },
    },
    core::{GUID, HRESULT, Interface, PCSTR, PCWSTR, s, w},
};

use super::pack::{Encoder, FPS, Picture, SIZE, SOUND_BITS, VIDEO_BITS};
use crate::audio::tape::RATE;

type Raw = *mut c_void;

/// The few functions that everything else comes from.
struct Library {
    shutdown: unsafe extern "system" fn() -> HRESULT,
    media_type: unsafe extern "system" fn(*mut Raw) -> HRESULT,
    sample: unsafe extern "system" fn(*mut Raw) -> HRESULT,
    buffer: unsafe extern "system" fn(u32, *mut Raw) -> HRESULT,
    attributes: unsafe extern "system" fn(*mut Raw, u32) -> HRESULT,
    writer: unsafe extern "system" fn(PCWSTR, Raw, Raw, *mut Raw) -> HRESULT,
}

fn made<T: Interface>(make: impl FnOnce(*mut Raw) -> HRESULT) -> windows::core::Result<T> {
    let mut raw = null_mut();
    make(&mut raw).ok()?;
    if raw.is_null() {
        return Err(windows::Win32::Foundation::E_POINTER.into());
    }
    // SAFETY: it says that it worked, and what it made is ours.
    Ok(unsafe { T::from_raw(raw) })
}

impl Library {
    fn open() -> windows::core::Result<Self> {
        // SAFETY: only from the folder of Windows itself, and with the signatures in its headers.
        unsafe {
            let plat = LoadLibraryExW(w!("mfplat.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32)?;
            let files = LoadLibraryExW(w!("mfreadwrite.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32)?;
            let find = |module, name: PCSTR| GetProcAddress(module, name).ok_or_else(windows::core::Error::from_thread);
            let startup: unsafe extern "system" fn(u32, u32) -> HRESULT = transmute(find(plat, s!("MFStartup"))?);
            let it = Self {
                shutdown: transmute(find(plat, s!("MFShutdown"))?),
                media_type: transmute(find(plat, s!("MFCreateMediaType"))?),
                sample: transmute(find(plat, s!("MFCreateSample"))?),
                buffer: transmute(find(plat, s!("MFCreateMemoryBuffer"))?),
                attributes: transmute(find(plat, s!("MFCreateAttributes"))?),
                writer: transmute(find(files, s!("MFCreateSinkWriterFromURL"))?),
            };
            // Of this thread, which is ours. That it was done before is fine too.
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            startup(MF_VERSION, MFSTARTUP_LITE).ok()?;
            Ok(it)
        }
    }

    fn kind(&self, major: &GUID, sub: &GUID, numbers: &[(GUID, u32)]) -> windows::core::Result<IMFMediaType> {
        // SAFETY: plain calls on an object that is there.
        unsafe {
            let it: IMFMediaType = made(|raw| (self.media_type)(raw))?;
            it.SetGUID(&MF_MT_MAJOR_TYPE, major)?;
            it.SetGUID(&MF_MT_SUBTYPE, sub)?;
            for (key, value) in numbers {
                it.SetUINT32(key, *value)?;
            }
            Ok(it)
        }
    }

    fn sample(&self, data: &[u8], at: i64, length: i64) -> windows::core::Result<IMFSample> {
        // SAFETY: the buffer is as long as what is copied into it.
        unsafe {
            let buffer: IMFMediaBuffer = made(|raw| (self.buffer)(data.len() as u32, raw))?;
            let mut to = null_mut();
            buffer.Lock(&mut to, None, None)?;
            std::ptr::copy_nonoverlapping(data.as_ptr(), to, data.len());
            buffer.Unlock()?;
            buffer.SetCurrentLength(data.len() as u32)?;
            let sample: IMFSample = made(|raw| (self.sample)(raw))?;
            sample.AddBuffer(&buffer)?;
            sample.SetSampleTime(at)?;
            sample.SetSampleDuration(length)?;
            Ok(sample)
        }
    }
}

pub struct Writer {
    /// None once it is let go, which must come before the library ends.
    writer: Option<IMFSinkWriter>,
    video: u32,
    audio: u32,
    pictures: i64,
    heard: i64,
    nv12: Vec<u8>,
    library: Library,
}

/// Times are in units of 100 ns.
const SECOND: i64 = 10_000_000;

fn pair(high: u32, low: u32) -> u64 {
    u64::from(high) << 32 | u64::from(low)
}

impl Writer {
    pub fn begin(path: &Path) -> Result<Self, String> {
        Self::open(path).map_err(|e| e.to_string())
    }

    fn open(path: &Path) -> windows::core::Result<Self> {
        let library = Library::open()?;
        let mut it = Self { writer: None, video: 0, audio: 0, pictures: 0, heard: 0, nv12: Vec::new(), library };
        let l = &it.library;
        let path: Vec<u16> = path.as_os_str().encode_wide().chain([0]).collect();
        let (width, height) = SIZE;
        let video = [
            (MF_MT_INTERLACE_MODE, MFVideoInterlace_Progressive.0 as u32),
            (MF_MT_YUV_MATRIX, MFVideoTransferMatrix_BT709.0 as u32),
            (MF_MT_VIDEO_PRIMARIES, MFVideoPrimaries_BT709.0 as u32),
            (MF_MT_TRANSFER_FUNCTION, MFVideoTransFunc_709.0 as u32),
            (MF_MT_VIDEO_NOMINAL_RANGE, MFNominalRange_16_235.0 as u32),
        ];
        let audio = [
            (MF_MT_AUDIO_SAMPLES_PER_SECOND, RATE),
            (MF_MT_AUDIO_NUM_CHANNELS, 2),
            (MF_MT_AUDIO_BITS_PER_SAMPLE, 16),
        ];
        let coded = l.kind(&MFMediaType_Video, &MFVideoFormat_H264, &video)?;
        let plain = l.kind(&MFMediaType_Video, &MFVideoFormat_NV12, &video)?;
        let aac = l.kind(&MFMediaType_Audio, &MFAudioFormat_AAC, &audio)?;
        let pcm = l.kind(&MFMediaType_Audio, &MFAudioFormat_PCM, &audio)?;
        // SAFETY: plain calls on objects that are there.
        unsafe {
            for kind in [&coded, &plain] {
                kind.SetUINT64(&MF_MT_FRAME_SIZE, pair(width, height))?;
                kind.SetUINT64(&MF_MT_FRAME_RATE, pair(FPS, 1))?;
                kind.SetUINT64(&MF_MT_PIXEL_ASPECT_RATIO, pair(1, 1))?;
            }
            coded.SetUINT32(&MF_MT_AVG_BITRATE, VIDEO_BITS)?;
            coded.SetUINT32(&MF_MT_MPEG2_PROFILE, eAVEncH264VProfile_High.0 as u32)?;
            aac.SetUINT32(&MF_MT_AUDIO_AVG_BYTES_PER_SECOND, SOUND_BITS / 8)?;
            pcm.SetUINT32(&MF_MT_AUDIO_BLOCK_ALIGNMENT, 4)?;
            pcm.SetUINT32(&MF_MT_AUDIO_AVG_BYTES_PER_SECOND, RATE * 4)?;
            let how: IMFAttributes = made(|raw| (l.attributes)(raw, 3))?;
            how.SetGUID(&MF_TRANSCODE_CONTAINERTYPE, &MFTranscodeContainerType_MPEG4)?;
            // A browser can start before it has all of it.
            how.SetUINT32(&MF_MPEG4SINK_MOOV_BEFORE_MDAT, 1)?;
            let writer: IMFSinkWriter = made(|raw| (l.writer)(PCWSTR(path.as_ptr()), null_mut(), how.as_raw(), raw))?;
            it.video = writer.AddStream(&coded)?;
            it.audio = writer.AddStream(&aac)?;
            writer.SetInputMediaType(it.video, &plain, None)?;
            writer.SetInputMediaType(it.audio, &pcm, None)?;
            writer.BeginWriting()?;
            it.writer = Some(writer);
        }
        Ok(it)
    }

    fn write(&mut self, picture: &Picture, sound: &[[i16; 2]]) -> windows::core::Result<()> {
        let Some(writer) = &self.writer else { return Ok(()) };
        picture.to_nv12(&mut self.nv12);
        let at = |n: i64| n * SECOND / i64::from(FPS);
        let time = at(self.pictures);
        let sample = self.library.sample(&self.nv12, time, at(self.pictures + 1) - time)?;
        // SAFETY: plain calls on objects that are there.
        unsafe { writer.WriteSample(self.video, &sample)? };
        self.pictures += 1;
        let at = |n: i64| n * SECOND / i64::from(RATE);
        let bytes: Vec<u8> = sound.iter().flatten().flat_map(|x| x.to_le_bytes()).collect();
        let (time, after) = (at(self.heard), self.heard + sound.len() as i64);
        let sample = self.library.sample(&bytes, time, at(after) - time)?;
        self.heard = after;
        // SAFETY: as above.
        unsafe { writer.WriteSample(self.audio, &sample) }
    }
}

impl Encoder for Writer {
    fn add(&mut self, picture: &Picture, sound: &[[i16; 2]]) -> Result<(), String> {
        self.write(picture, sound).map_err(|e| e.to_string())
    }

    fn finish(mut self: Box<Self>) -> Result<(), String> {
        let Some(writer) = self.writer.take() else { return Ok(()) };
        // SAFETY: nothing is written after this.
        unsafe { writer.Finalize() }.map_err(|e| e.to_string())
    }
}

impl Drop for Writer {
    fn drop(&mut self) {
        self.writer = None;
        // SAFETY: once for the one that began it, after all that it made is gone.
        let _ = unsafe { (self.library.shutdown)() };
    }
}
