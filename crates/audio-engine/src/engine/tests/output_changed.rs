//! `EngineEvent::OutputChanged`: emitted once per real change in the sink's own resolved
//! name, which is what the per-output equalizer (and, on Android, the route callback)
//! watches rather than the raw device name a `SetDevice` carried.

use super::*;

/// Stands in for `audio_cpal::CpalSink`: resolves "the system default" to a real name,
/// the same thing the brief requires a desktop sink to do.
#[derive(Clone)]
struct NamedSink {
    name: Option<String>,
}

impl NamedSink {
    fn for_device(device: Option<&str>) -> Self {
        Self {
            name: Some(device.unwrap_or("Default Speakers").to_string()),
        }
    }
}

impl AudioSink for NamedSink {
    fn open(&mut self, _sample_rate: u32, _channels: u16) -> Result<(), SinkError> {
        Ok(())
    }

    fn output_name(&self) -> Option<String> {
        self.name.clone()
    }

    fn write(&mut self, samples: &[f32]) -> Result<usize, SinkError> {
        Ok(samples.len())
    }

    fn latency(&self) -> Duration {
        Duration::ZERO
    }

    fn close(&mut self) {}
}

fn load_and_play(engine: &Engine) {
    let source = FileSource::open(fixture_path("tone_mono_44100.wav")).unwrap();
    send(
        engine,
        Command::Load {
            source: Box::new(source),
            hint: TrackMeta::default(),
            gain: TrackGain::default(),
        },
    );
    send(engine, Command::Play);
}

#[test]
fn loading_a_track_reports_the_sinks_resolved_name_once() {
    let (engine, events) = Engine::new(move |device| Box::new(NamedSink::for_device(device)));
    load_and_play(&engine);

    assert!(wait_for(&events, Duration::from_secs(3), |event| {
        matches!(
            event,
            EngineEvent::OutputChanged { name } if name.as_deref() == Some("Default Speakers")
        )
    }));

    send(&engine, Command::Stop);
    // A second `Load` opens the sink again, but the resolved name is unchanged, so this
    // must not fire a second time.
    let source = FileSource::open(fixture_path("tone_mono_44100.wav")).unwrap();
    send(
        &engine,
        Command::Load {
            source: Box::new(source),
            hint: TrackMeta::default(),
            gain: TrackGain::default(),
        },
    );
    std::thread::sleep(Duration::from_millis(200));
    let repeats = std::iter::from_fn(|| events.try_recv().ok())
        .filter(|event| matches!(event, EngineEvent::OutputChanged { .. }))
        .count();
    assert_eq!(
        repeats, 0,
        "the name did not change, so this must not fire again"
    );
}

#[test]
fn switching_devices_reports_the_new_resolved_name() {
    let (engine, events) = Engine::new(move |device| Box::new(NamedSink::for_device(device)));
    load_and_play(&engine);
    assert!(wait_for(&events, Duration::from_secs(3), |event| {
        matches!(event, EngineEvent::OutputChanged { .. })
    }));

    send(&engine, Command::SetDevice(Some("Car USB".to_string())));
    assert!(
        wait_for(&events, Duration::from_secs(3), |event| {
            matches!(
                event,
                EngineEvent::OutputChanged { name } if name.as_deref() == Some("Car USB")
            )
        }),
        "switching the device should report the new output"
    );
}

#[test]
fn setting_the_same_device_twice_reports_the_change_only_once() {
    let (engine, events) = Engine::new(move |device| Box::new(NamedSink::for_device(device)));
    load_and_play(&engine);
    assert!(wait_for(&events, Duration::from_secs(3), |event| {
        matches!(event, EngineEvent::OutputChanged { .. })
    }));

    for _ in 0..3 {
        send(&engine, Command::SetDevice(Some("Car USB".to_string())));
    }
    assert!(wait_for(&events, Duration::from_secs(3), |event| {
        matches!(
            event,
            EngineEvent::OutputChanged { name } if name.as_deref() == Some("Car USB")
        )
    }));
    std::thread::sleep(Duration::from_millis(200));
    let repeats = std::iter::from_fn(|| events.try_recv().ok())
        .filter(|event| matches!(event, EngineEvent::OutputChanged { .. }))
        .count();
    assert_eq!(
        repeats, 0,
        "the repeated SetDevice is already a no-op at the command level"
    );
}
