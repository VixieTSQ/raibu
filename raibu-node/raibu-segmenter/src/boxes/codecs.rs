use bytes::{Bytes, BytesMut};

use raibu_shared::codecs::{
    AudioConfiguration as _, Configuration, TimingParameters, VideoConfiguration as _, aac, av1,
    avc, four_cc, opus,
};

use crate::{
    TrackType,
    boxes::{
        BoxContainer, FileTypeBox,
        movie::{
            ChunkOffsetBox, DataEntryUrlBox, DataInformationBox, DataReferenceBox, HandlerBox,
            MediaBox, MediaHeaderBox, MediaInformationBox, MediaInformationHeaderBox, MovieBox,
            MovieExtendsBox, MovieHeaderBox, SampleDescriptionBox, SampleSizeBox, SampleTableBox,
            SampleToChunkBox, SoundMediaHeaderBox, TimeToSampleBox, TrackBox, TrackExtendsBox,
            TrackHeaderBox, TrackHeaderFlags, VideoMediaHeaderBox,
            sample_entry::{
                AV1CodecConfigurationBox, AudioSampleEntryContainer, Av1SampleEntry,
                AvcConfigurationBox, AvcSampleEntry, DecoderConfigDescriptor,
                DecoderSpecificInfoDescriptor, DescriptorContainer, ElementaryStreamDescriptor,
                ElementaryStreamDescriptorBox, Mp4AudioSampleEntry, ObjectType, OpusSampleEntry,
                OpusSpecificBox, SampleEntry, SyncLayerConfigDescriptor,
                VisualSampleEntryContainer,
            },
        },
    },
};

pub trait MediaInitializationSection: Configuration {
    const TRACK_TYPE: TrackType;

    fn get_sample_entry(&self) -> impl SampleEntry;

    fn get_width(&self) -> u16;
    fn get_height(&self) -> u16;
}

impl MediaInitializationSection for avc::Configuration {
    const TRACK_TYPE: TrackType = TrackType::Video;

    fn get_sample_entry(&self) -> impl SampleEntry {
        VisualSampleEntryContainer {
            width: self.get_width_pixels(),
            height: self.get_height_pixels(),
            horiz_resolution:
                VisualSampleEntryContainer::<AvcSampleEntry>::DEFAULT_HORIZ_RESOLUTION,
            vert_resolution: VisualSampleEntryContainer::<AvcSampleEntry>::DEFAULT_VERT_RESOLUTION,
            frame_count: VisualSampleEntryContainer::<AvcSampleEntry>::DEFAULT_FRAME_COUNT,
            compressor_name: "",
            depth: VisualSampleEntryContainer::<AvcSampleEntry>::DEFAULT_DEPTH,
            inner: AvcSampleEntry {
                avc_configuration_box: BoxContainer(AvcConfigurationBox {
                    avc_decoder_configuration_record: self
                        .as_decoder_configuration_record()
                        .clone(),
                }),
            },
        }
    }

    fn get_width(&self) -> u16 {
        self.get_width_pixels()
    }

    fn get_height(&self) -> u16 {
        self.get_height_pixels()
    }
}

impl MediaInitializationSection for av1::Configuration {
    const TRACK_TYPE: TrackType = TrackType::Video;

    fn get_sample_entry(&self) -> impl SampleEntry {
        VisualSampleEntryContainer {
            width: self.get_width_pixels(),
            height: self.get_height_pixels(),
            horiz_resolution:
                VisualSampleEntryContainer::<AvcSampleEntry>::DEFAULT_HORIZ_RESOLUTION,
            vert_resolution: VisualSampleEntryContainer::<AvcSampleEntry>::DEFAULT_VERT_RESOLUTION,
            frame_count: VisualSampleEntryContainer::<AvcSampleEntry>::DEFAULT_FRAME_COUNT,
            compressor_name: "AOM Coding",
            depth: VisualSampleEntryContainer::<AvcSampleEntry>::DEFAULT_DEPTH,
            inner: Av1SampleEntry {
                config: BoxContainer(AV1CodecConfigurationBox {
                    config: self.clone(),
                }),
            },
        }
    }

    fn get_width(&self) -> u16 {
        self.get_width_pixels()
    }

    fn get_height(&self) -> u16 {
        self.get_height_pixels()
    }
}

impl MediaInitializationSection for aac::Configuration {
    const TRACK_TYPE: TrackType = TrackType::Audio;

    fn get_sample_entry(&self) -> impl SampleEntry {
        AudioSampleEntryContainer {
            channel_count: self.get_number_of_channels().into(),
            sample_size: AudioSampleEntryContainer::<Mp4AudioSampleEntry>::DEFAULT_SAMPLE_SIZE,
            sample_rate: self.get_clock_rate_hertz(),
            inner: Mp4AudioSampleEntry {
                elementary_stream_descriptor: BoxContainer(ElementaryStreamDescriptorBox {
                    elementary_stream_descriptor: DescriptorContainer {
                        inner: ElementaryStreamDescriptor {
                            stream_id: 1,
                            stream_priority: 0,
                            decoder_config_descriptor: DescriptorContainer {
                                inner: DecoderConfigDescriptor {
                                    object_type: ObjectType::Aac,
                                    decoder_specific_info_descriptor: DescriptorContainer {
                                        inner: DecoderSpecificInfoDescriptor {
                                            info: self.data.clone(),
                                        },
                                    },
                                },
                            },
                            sync_layer_config_descriptor: DescriptorContainer {
                                inner: SyncLayerConfigDescriptor {},
                            },
                        },
                    },
                }),
            },
        }
    }

    fn get_width(&self) -> u16 {
        0
    }

    fn get_height(&self) -> u16 {
        0
    }
}

impl MediaInitializationSection for opus::Configuration {
    const TRACK_TYPE: TrackType = TrackType::Audio;

    fn get_sample_entry(&self) -> impl SampleEntry {
        AudioSampleEntryContainer {
            channel_count: self.get_number_of_channels().into(),
            sample_size: AudioSampleEntryContainer::<Mp4AudioSampleEntry>::DEFAULT_SAMPLE_SIZE,
            sample_rate: opus::EXTERIOR_CLOCK_RATE_HERTZ,
            inner: OpusSampleEntry {
                opus_specific_box: BoxContainer(OpusSpecificBox {
                    configuration: self.clone(),
                }),
            },
        }
    }

    fn get_width(&self) -> u16 {
        0
    }

    fn get_height(&self) -> u16 {
        0
    }
}

const COMPATIBLE_BRANDS: [u32; 6] = [
    four_cc(b"iso6"),
    four_cc(b"mp41"),
    four_cc(b"mp42"),
    four_cc(b"isom"),
    four_cc(b"hlsf"),
    four_cc(b"av01"),
];
pub fn serialize_media_initialization_section<C: MediaInitializationSection>(config: &C) -> Bytes {
    let ftyp = BoxContainer(FileTypeBox {
        major_brand: four_cc(b"mp42"),
        minor_brand: 1,
        compatible_brands: &COMPATIBLE_BRANDS,
    });

    let movie = BoxContainer(MovieBox {
        header: BoxContainer(MovieHeaderBox {
            creation_time: 0,
            modification_time: 0,
            clock_rate_hertz: config.get_clock_rate_hertz(),
            duration: 0,
            rate: MovieHeaderBox::DEFAULT_RATE,
            volume: MovieHeaderBox::DEFAULT_VOLUME,
            matrix: &MovieHeaderBox::DEFAULT_MATRIX,
            next_track_id: 2,
        }),
        track: BoxContainer(TrackBox {
            header: BoxContainer(TrackHeaderBox {
                flags: TrackHeaderFlags {
                    enabled: true,
                    in_movie: true,
                    in_preview: true,
                    size_is_aspect_ratio: false,
                },
                creation_time: 0,
                modification_time: 0,
                track_id: 1,
                duration: 0,
                layer: TrackHeaderBox::DEFAULT_LAYER,
                alternate_group: TrackHeaderBox::DEFAULT_ALTERNATE_GROUP,
                volume: if C::TRACK_TYPE == TrackType::Audio {
                    TrackHeaderBox::DEFAULT_VOLUME_AUDIO_TRACK
                } else {
                    TrackHeaderBox::DEFAULT_VOLUME_VIDEO_TRACK
                },
                matrix: &TrackHeaderBox::DEFAULT_MATRIX,
                width: config.get_width(),
                height: config.get_height(),
            }),
            media: BoxContainer(MediaBox {
                header: BoxContainer(MediaHeaderBox {
                    creation_time: 0,
                    modification_time: 0,
                    clock_rate_hertz: config.get_clock_rate_hertz(),
                    duration: 0,

                    // "und" -> 0x75 0x6e 0x64 -> 0x15 0xE 0x4 -> 0b10101 0b01110 0b00100
                    language: 0b0_10101_01110_00100,
                }),
                handler: BoxContainer(if C::TRACK_TYPE == TrackType::Video {
                    HandlerBox {
                        handler_type: four_cc(b"vide"),
                        name: "VideoHandler",
                    }
                } else {
                    HandlerBox {
                        handler_type: four_cc(b"soun"),
                        name: "SoundHandler",
                    }
                }),
                information: BoxContainer(MediaInformationBox {
                    header: if C::TRACK_TYPE == TrackType::Video {
                        MediaInformationHeaderBox::Video(BoxContainer(VideoMediaHeaderBox {
                            graphics_mode: VideoMediaHeaderBox::DEFAULT_GRAPHICS_MODE,
                            op_color: VideoMediaHeaderBox::DEFAULT_OP_COLOR,
                        }))
                    } else {
                        MediaInformationHeaderBox::Audio(BoxContainer(SoundMediaHeaderBox {
                            balance: SoundMediaHeaderBox::DEFAULT_BALANCE,
                        }))
                    },
                    sample_table: BoxContainer(SampleTableBox {
                        description: BoxContainer(SampleDescriptionBox::new(
                            config.get_sample_entry(),
                        )),
                        time_to_sample: BoxContainer(TimeToSampleBox {}),
                        sample_size: BoxContainer(SampleSizeBox {}),
                        sample_to_chunk: BoxContainer(SampleToChunkBox {}),
                        chunk_offset: BoxContainer(ChunkOffsetBox {}),
                    }),
                    data_information: BoxContainer(DataInformationBox {
                        reference: BoxContainer(DataReferenceBox {
                            url: BoxContainer(DataEntryUrlBox {}),
                        }),
                    }),
                }),
            }),
        }),
        extends: BoxContainer(MovieExtendsBox {
            track: BoxContainer(TrackExtendsBox { track_id: 1 }),
        }),
    });

    {
        let mut output = BytesMut::with_capacity(
            ftyp.serialized_length_bytes() + movie.serialized_length_bytes(),
        );

        ftyp.serialize(&mut output);
        movie.serialize(&mut output);

        output.freeze()
    }
}
