use novo_examples::analog::{AnalogCard, InjectLoop, Level, Signal};

fn a_loop() -> InjectLoop {
    InjectLoop {
        signal: Signal::Current,
        card: AnalogCard::Generic,
        low: 0.0,
        high: 10.0,
        unit: "bar".into(),
        alarm_low: Some(1.0),
        alarm_high: Some(9.0),
    }
}

#[test]
fn twelve_milliamps_is_half_the_range() {
    let r = a_loop().inject(12.0);
    assert_eq!(r.counts, 13824);
    assert_eq!(r.value, Some(5.0));
    assert_eq!((r.state.as_str(), r.level), ("normal", Level::Ok));
}

#[test]
fn faults_alarms_and_saturation_are_named() {
    let l = a_loop();
    assert_eq!(l.inject(0.0).value, None);
    assert!(l.inject(3.5).state.starts_with("broken wire"));
    assert_eq!(l.inject(3.5).counts, 32767);
    assert_eq!(l.inject(23.0).counts, 32767);
    assert_eq!(l.inject(20.0).state, "high alarm");
    assert_eq!(l.inject(5.0).state, "low alarm");
    let mut quiet = a_loop();
    quiet.card = AnalogCard::SiemensAi8UiHf;
    quiet.alarm_low = None;
    quiet.alarm_high = None;
    assert_eq!(quiet.inject(3.8).state, "below the range (undershoot)");
    assert_eq!(quiet.inject(21.0).state, "above the range (overshoot)");
}

#[test]
fn zero_volts_is_not_called_normal() {
    let mut l = a_loop();
    l.signal = Signal::Voltage;
    l.alarm_low = None;
    let r = l.inject(0.0);
    assert_eq!(r.level, Level::Warn);
    assert!(r.state.contains("broken 0-10 V wire"), "{}", r.state);
}
