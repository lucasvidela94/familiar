use familiar::hex::sse::{SegmentData, SseDecoder, StreamEvent};
use proptest::prelude::*;

const FIXTURE: &str = concat!(
    ": keep-alive\n\n",
    "data: {\"type\":\"ready\",\"id\":1,\"model\":\"parakeet_v3\",\"language\":\"es\",",
    "\"sampleFormat\":\"f32le\",\"partials\":true}\n\n",
    "data: {\"type\":\"partial\",\"segment\":0,\"stable\":\"abrí fi\",\"tentative\":\"refox\"}\n\n",
    "data: {\"type\":\"segment\",\"segment\":0,\"startMs\":0,\"endMs\":1200,",
    "\"text\":\"abrí Firefox\"}\n\n",
    "data: {\"type\":\"final\",\"text\":\"abrí Firefox\",",
    "\"segments\":[{\"segment\":0,\"startMs\":0,\"endMs\":1200,\"text\":\"abrí Firefox\"}],",
    "\"durationMs\":1200}\n\n"
);

fn expected_events() -> Vec<StreamEvent> {
    vec![
        StreamEvent::Ready {
            id: 1,
            model: "parakeet_v3".to_owned(),
            language: "es".to_owned(),
            sample_format: "f32le".to_owned(),
            partials: true,
        },
        StreamEvent::Partial {
            segment: 0,
            stable: "abrí fi".to_owned(),
            tentative: "refox".to_owned(),
        },
        StreamEvent::Segment {
            segment: 0,
            start_ms: 0,
            end_ms: 1_200,
            text: "abrí Firefox".to_owned(),
        },
        StreamEvent::Final {
            text: "abrí Firefox".to_owned(),
            segments: vec![SegmentData {
                segment: 0,
                start_ms: 0,
                end_ms: 1_200,
                text: "abrí Firefox".to_owned(),
            }],
            duration_ms: 1_200,
        },
    ]
}

#[test]
fn decodes_events_and_ignores_keepalive_comments() {
    let mut decoder = SseDecoder::new();
    let events = decoder.feed(FIXTURE.as_bytes()).unwrap();
    assert_eq!(events, expected_events());
}

#[test]
fn crlf_lines_are_accepted() {
    let crlf = FIXTURE.replace('\n', "\r\n");
    let mut decoder = SseDecoder::new();
    let events = decoder.feed(crlf.as_bytes()).unwrap();
    assert_eq!(events, expected_events());
}

proptest! {
    #[test]
    fn chunk_boundaries_do_not_change_decoded_events(
        chunk_sizes in prop::collection::vec(1_usize..=64, 0..80)
    ) {
        let bytes = FIXTURE.as_bytes();
        let mut decoder = SseDecoder::new();
        let mut events = Vec::new();
        let mut offset = 0_usize;
        for size in chunk_sizes {
            if offset >= bytes.len() {
                break;
            }
            let end = (offset + size).min(bytes.len());
            events.extend(decoder.feed(&bytes[offset..end]).unwrap());
            offset = end;
        }
        if offset < bytes.len() {
            events.extend(decoder.feed(&bytes[offset..]).unwrap());
        }
        prop_assert_eq!(events, expected_events());
    }
}
