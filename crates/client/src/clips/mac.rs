//! The encoder that every Mac has, through AVFoundation.

use std::{path::Path, ptr::NonNull, time::Duration};

use objc2::{Message, rc::{Retained, autoreleasepool}, runtime::AnyObject};
use objc2_av_foundation::{
    AVAssetWriter, AVAssetWriterInput, AVAssetWriterInputPixelBufferAdaptor, AVAssetWriterStatus, AVFileTypeMPEG4,
    AVMediaTypeAudio, AVMediaTypeVideo, AVVideoAverageBitRateKey, AVVideoCodecKey, AVVideoCodecTypeH264,
    AVVideoColorPrimariesKey, AVVideoColorPrimaries_ITU_R_709_2, AVVideoColorPropertiesKey, AVVideoCompressionPropertiesKey,
    AVVideoHeightKey, AVVideoProfileLevelH264HighAutoLevel, AVVideoProfileLevelKey, AVVideoTransferFunctionKey,
    AVVideoTransferFunction_ITU_R_709_2, AVVideoWidthKey, AVVideoYCbCrMatrixKey, AVVideoYCbCrMatrix_ITU_R_709_2,
};
use objc2_core_audio_types::{AudioStreamBasicDescription, kAudioFormatFlagIsPacked, kAudioFormatFlagIsSignedInteger, kAudioFormatLinearPCM, kAudioFormatMPEG4AAC};
use objc2_core_foundation::{CFRetained, CFString};
use objc2_core_media::{CMAudioFormatDescriptionCreate, CMBlockBuffer, CMFormatDescription, CMSampleBuffer, CMSampleTimingInfo, CMTime, kCMBlockBufferAssureMemoryNowFlag, kCMTimeInvalid};
use objc2_core_video::{
    CVPixelBufferGetBaseAddress, CVPixelBufferGetBytesPerRow, CVPixelBufferLockBaseAddress, CVPixelBufferLockFlags,
    CVPixelBufferPool, CVPixelBufferUnlockBaseAddress, kCVPixelBufferHeightKey, kCVPixelBufferPixelFormatTypeKey,
    kCVPixelBufferWidthKey, kCVPixelFormatType_32BGRA,
};
use objc2_foundation::{NSDictionary, NSNumber, NSString, NSURL};

use super::pack::{Encoder, FPS, Picture, SIZE, SOUND_BITS, VIDEO_BITS};
use crate::audio::tape::RATE;

type Settings = NSDictionary<NSString, AnyObject>;

pub struct Writer {
    writer: Retained<AVAssetWriter>,
    video: Retained<AVAssetWriterInput>,
    audio: Retained<AVAssetWriterInput>,
    pixels: Retained<AVAssetWriterInputPixelBufferAdaptor>,
    format: CFRetained<CMFormatDescription>,
    pictures: i64,
    heard: i64,
}

fn number(n: u32) -> Retained<AnyObject> {
    NSNumber::new_u32(n).into()
}

/// The names of the settings are missing only on systems older than what they are for.
fn settings(all: &[(Option<&NSString>, Retained<AnyObject>)]) -> Result<Retained<Settings>, String> {
    let keys = all.iter().map(|(key, _)| key.ok_or("macOS doesn't know a setting for video")).collect::<Result<Vec<_>, _>>()?;
    let values: Vec<&AnyObject> = all.iter().map(|(_, value)| &**value).collect();
    Ok(NSDictionary::from_slices(&keys, &values))
}

fn word(text: Option<&'static NSString>) -> Result<Retained<AnyObject>, String> {
    Ok(text.ok_or("macOS doesn't know a word for video")?.retain().into())
}

/// The same thing under two names.
fn bridged(text: &'static CFString) -> &'static NSString {
    // SAFETY: Apple guarantees that one can be used as the other.
    unsafe { &*(text as *const CFString).cast::<NSString>() }
}

impl Writer {
    pub fn begin(path: &Path) -> Result<Self, String> {
        // It doesn't write over anything.
        let _ = std::fs::remove_file(path);
        autoreleasepool(|_| Self::open(path))
    }

    fn open(path: &Path) -> Result<Self, String> {
        let url = NSURL::fileURLWithPath(&NSString::from_str(path.to_str().ok_or("the name of the folder can't be written")?));
        // SAFETY: the settings are what the headers ask for, and everything lives long enough.
        unsafe {
            let (mp4, seen, heard) = (AVFileTypeMPEG4, AVMediaTypeVideo, AVMediaTypeAudio);
            let (mp4, seen, heard) = (mp4.ok_or("no MP4")?, seen.ok_or("no video")?, heard.ok_or("no sound")?);
            let writer = AVAssetWriter::assetWriterWithURL_fileType_error(&url, mp4).map_err(|e| e.to_string())?;
            writer.setShouldOptimizeForNetworkUse(true);
            let quality = settings(&[
                (AVVideoAverageBitRateKey, number(VIDEO_BITS)),
                (AVVideoProfileLevelKey, word(AVVideoProfileLevelH264HighAutoLevel)?),
            ])?;
            let colors = settings(&[
                (AVVideoColorPrimariesKey, word(AVVideoColorPrimaries_ITU_R_709_2)?),
                (AVVideoTransferFunctionKey, word(AVVideoTransferFunction_ITU_R_709_2)?),
                (AVVideoYCbCrMatrixKey, word(AVVideoYCbCrMatrix_ITU_R_709_2)?),
            ])?;
            let video = settings(&[
                (AVVideoCodecKey, word(AVVideoCodecTypeH264)?),
                (AVVideoWidthKey, number(SIZE.0)),
                (AVVideoHeightKey, number(SIZE.1)),
                (AVVideoCompressionPropertiesKey, quality.into()),
                (AVVideoColorPropertiesKey, colors.into()),
            ])?;
            let names = ["AVFormatIDKey", "AVSampleRateKey", "AVNumberOfChannelsKey", "AVEncoderBitRateKey"].map(NSString::from_str);
            let audio = settings(&[
                (Some(&*names[0]), number(kAudioFormatMPEG4AAC)),
                (Some(&*names[1]), number(RATE)),
                (Some(&*names[2]), number(2)),
                (Some(&*names[3]), number(SOUND_BITS)),
            ])?;
            // What it can't do it says by throwing something that ends the game, so it is asked before.
            if !writer.canApplyOutputSettings_forMediaType(Some(&video), seen) || !writer.canApplyOutputSettings_forMediaType(Some(&audio), heard) {
                return Err("this Mac can't write such a video".into());
            }
            let video = AVAssetWriterInput::assetWriterInputWithMediaType_outputSettings(seen, Some(&video));
            let audio = AVAssetWriterInput::assetWriterInputWithMediaType_outputSettings(heard, Some(&audio));
            let raw = settings(&[
                (Some(bridged(kCVPixelBufferPixelFormatTypeKey)), number(kCVPixelFormatType_32BGRA)),
                (Some(bridged(kCVPixelBufferWidthKey)), number(SIZE.0)),
                (Some(bridged(kCVPixelBufferHeightKey)), number(SIZE.1)),
            ])?;
            let pixels = AVAssetWriterInputPixelBufferAdaptor::assetWriterInputPixelBufferAdaptorWithAssetWriterInput_sourcePixelBufferAttributes(&video, Some(&raw));
            for input in [&video, &audio] {
                input.setExpectsMediaDataInRealTime(false);
                if !writer.canAddInput(input) {
                    return Err("this Mac can't write both pictures and sound".into());
                }
                writer.addInput(input);
            }
            let mut plain = AudioStreamBasicDescription {
                mSampleRate: f64::from(RATE),
                mFormatID: kAudioFormatLinearPCM,
                mFormatFlags: kAudioFormatFlagIsSignedInteger | kAudioFormatFlagIsPacked,
                mBytesPerPacket: 4,
                mFramesPerPacket: 1,
                mBytesPerFrame: 4,
                mChannelsPerFrame: 2,
                mBitsPerChannel: 16,
                mReserved: 0,
            };
            let mut format = std::ptr::null();
            let status = CMAudioFormatDescriptionCreate(None, NonNull::from(&mut plain), 0, std::ptr::null(), 0, std::ptr::null(), None, NonNull::from(&mut format));
            let format = NonNull::new(format.cast_mut()).filter(|_| status == 0).ok_or_else(|| format!("no format for sound: {status}"))?;
            let format = CFRetained::from_raw(format);
            let it = Self { writer, video, audio, pixels, format, pictures: 0, heard: 0 };
            if !it.writer.startWriting() {
                return Err(it.problem());
            }
            it.writer.startSessionAtSourceTime(CMTime::new(0, FPS as i32));
            Ok(it)
        }
    }

    fn problem(&self) -> String {
        // SAFETY: a plain question.
        unsafe { self.writer.error() }.map_or_else(|| "macOS didn't say why".into(), |e| e.to_string())
    }

    /// Until it takes more. To push it would end the game.
    fn wait(&self, input: &AVAssetWriterInput) -> Result<(), String> {
        for _ in 0..5000 {
            // SAFETY: plain questions.
            unsafe {
                if self.writer.status() != AVAssetWriterStatus::Writing {
                    return Err(self.problem());
                }
                if input.isReadyForMoreMediaData() {
                    return Ok(());
                }
            }
            std::thread::sleep(Duration::from_millis(2));
        }
        Err("the encoder has stopped".into())
    }

    fn see(&mut self, picture: &Picture) -> Result<(), String> {
        self.wait(&self.video)?;
        // SAFETY: the buffer is locked while it is written to, and only rows that it has are.
        unsafe {
            let pool = self.pixels.pixelBufferPool().ok_or("no room for pictures")?;
            let mut buffer = std::ptr::null_mut();
            let status = CVPixelBufferPool::create_pixel_buffer(None, &pool, NonNull::from(&mut buffer));
            let buffer = NonNull::new(buffer).filter(|_| status == 0).ok_or_else(|| format!("no room for a picture: {status}"))?;
            let buffer = CFRetained::from_raw(buffer);
            let status = CVPixelBufferLockBaseAddress(&buffer, CVPixelBufferLockFlags(0));
            if status != 0 {
                return Err(format!("a picture can't be written: {status}"));
            }
            let (to, wide) = (CVPixelBufferGetBaseAddress(&buffer).cast::<u8>(), CVPixelBufferGetBytesPerRow(&buffer));
            let row = SIZE.0 as usize * 4;
            if !to.is_null() && wide >= row {
                for (y, from) in picture.0.chunks_exact(row).enumerate() {
                    let to = std::slice::from_raw_parts_mut(to.add(y * wide), row);
                    for (to, from) in to.chunks_exact_mut(4).zip(from.chunks_exact(4)) {
                        to.copy_from_slice(&[from[2], from[1], from[0], 255]);
                    }
                }
            }
            CVPixelBufferUnlockBaseAddress(&buffer, CVPixelBufferLockFlags(0));
            if !self.pixels.appendPixelBuffer_withPresentationTime(&buffer, CMTime::new(self.pictures, FPS as i32)) {
                return Err(self.problem());
            }
        }
        self.pictures += 1;
        Ok(())
    }

    fn hear(&mut self, sound: &[[i16; 2]]) -> Result<(), String> {
        self.wait(&self.audio)?;
        let bytes = size_of_val(sound);
        let Some(first) = NonNull::new(sound.as_ptr().cast_mut()).filter(|_| bytes > 0) else { return Ok(()) };
        // SAFETY: the buffer has room for all of it, and makes a copy.
        unsafe {
            let mut block = std::ptr::null_mut();
            let status = CMBlockBuffer::create_with_memory_block(
                None, std::ptr::null_mut(), bytes, None, std::ptr::null(), 0, bytes, kCMBlockBufferAssureMemoryNowFlag, NonNull::from(&mut block),
            );
            let block = NonNull::new(block).filter(|_| status == 0).ok_or_else(|| format!("no room for sound: {status}"))?;
            let block = CFRetained::from_raw(block);
            let status = CMBlockBuffer::replace_data_bytes(first.cast(), &block, 0, bytes);
            if status != 0 {
                return Err(format!("sound can't be written: {status}"));
            }
            let timing = CMSampleTimingInfo {
                duration: CMTime::new(1, RATE as i32),
                presentationTimeStamp: CMTime::new(self.heard, RATE as i32),
                decodeTimeStamp: kCMTimeInvalid,
            };
            let (size, mut sample) = (4usize, std::ptr::null_mut());
            let status = CMSampleBuffer::create_ready(None, Some(&block), Some(&self.format), sound.len() as _, 1, &timing, 1, &size, NonNull::from(&mut sample));
            let sample = NonNull::new(sample).filter(|_| status == 0).ok_or_else(|| format!("no sample of sound: {status}"))?;
            if !self.audio.appendSampleBuffer(&CFRetained::from_raw(sample)) {
                return Err(self.problem());
            }
        }
        self.heard += sound.len() as i64;
        Ok(())
    }
}

impl Encoder for Writer {
    fn add(&mut self, picture: &Picture, sound: &[[i16; 2]]) -> Result<(), String> {
        autoreleasepool(|_| {
            self.see(picture)?;
            self.hear(sound)
        })
    }

    fn finish(self: Box<Self>) -> Result<(), String> {
        // SAFETY: nothing is added after this. It may wait, for this thread has nothing else to do.
        autoreleasepool(|_| unsafe {
            self.video.markAsFinished();
            self.audio.markAsFinished();
            #[allow(deprecated)]
            let done = self.writer.finishWriting();
            if done && self.writer.status() == AVAssetWriterStatus::Completed { Ok(()) } else { Err(self.problem()) }
        })
    }
}

impl Drop for Writer {
    fn drop(&mut self) {
        // SAFETY: only what is still being written can be given up.
        unsafe {
            if self.writer.status() == AVAssetWriterStatus::Writing {
                self.writer.cancelWriting();
            }
        }
    }
}
