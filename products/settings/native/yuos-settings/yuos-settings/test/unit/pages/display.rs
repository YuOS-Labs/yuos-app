#[test]
fn test_cache_rates() {
    let rates: &[u32] = &[10000, 11006, 100004, 100005];

    let mut cached = vec![];

    cache_rates(&mut cached, rates);

    assert_eq!(cached, vec!["10 Hz", "11 Hz", "100.04 Hz", "100.05 Hz"])
}

fn arrangement_fixture() -> (List, Vec<OutputKey>) {
    let mut list = List::default();
    let mode = list.modes.insert(cosmic_randr_shell::Mode {
        size: (1920, 1080),
        refresh_rate: 60_000,
        preferred: true,
    });
    let keys = (0..3)
        .map(|index| {
            list.outputs.insert(Output {
                name: format!("DP-{index}"),
                enabled: true,
                make: None,
                model: String::new(),
                serial_number: String::new(),
                mirroring: None,
                physical: (0, 0),
                position: (index * 1920, 0),
                scale: 1.0,
                transform: Some(Transform::Normal),
                modes: vec![mode],
                current: Some(mode),
                adaptive_sync: None,
                adaptive_sync_availability: None,
                xwayland_primary: None,
            })
        })
        .collect();
    (list, keys)
}

#[test]
fn arrangement_preview_survives_refresh_until_discarded() {
    let (list, keys) = arrangement_fixture();
    let mut page = Page::default();
    page.committed_layout = crate::display_settings::layout(&list);
    page.list = list;
    let _ = page.update(Message::Position("DP-2".into(), -1920, 0));
    assert!(page.arrangement_dirty());
    let _ = page.update(Message::Update {
        randr: Arc::new(Ok(arrangement_fixture().0)),
    });
    assert_eq!(page.list.outputs[keys[2]].position, (-1920, 0));
    page.discard_arrangement();
    assert!(!page.arrangement_dirty());
    assert_eq!(page.list.outputs[keys[2]].position, (3840, 0));
}

#[test]
fn arrangement_drop_does_not_leave_a_gap_when_moving_the_middle_display() {
    let (mut list, keys) = arrangement_fixture();
    let dragged = cosmic::iced::Rectangle {
        x: 5760.0,
        y: 0.0,
        ..arrangement::logical_region(&list, keys[1]).unwrap()
    };
    let snapped = arrangement::snap_region(&list, keys[1], dragged, 8.0).unwrap();
    assert_eq!((snapped.x, snapped.y), (1920.0, 0.0));

    list.outputs[keys[1]].position = (snapped.x as i32, snapped.y as i32);
    assert!(arrangement::connected(&list));
}

#[test]
fn arrangement_drop_keeps_screens_connected_without_overlap() {
    let (mut list, keys) = arrangement_fixture();
    assert!(arrangement::connected(&list));
    let dragged = cosmic::iced::Rectangle {
        x: -2000.0,
        y: -10.0,
        ..arrangement::logical_region(&list, keys[2]).unwrap()
    };
    let snapped = arrangement::snap_region(&list, keys[2], dragged, 96.0).unwrap();
    assert_eq!((snapped.x, snapped.y), (-1920.0, 0.0));
    list.outputs[keys[2]].position = (snapped.x as i32, snapped.y as i32);
    assert!(arrangement::connected(&list));
    list.outputs[keys[0]].position = (10, 0);
    assert!(!arrangement::connected(&list));
    list.outputs[keys[0]].position = (-10, 0);
    assert!(!arrangement::connected(&list));
}

#[test]
fn arrangement_accounts_for_rotation_scale_and_negative_positions() {
    let (mut list, keys) = arrangement_fixture();
    let output = &mut list.outputs[keys[0]];
    output.scale = 1.5;
    output.transform = Some(Transform::Rotate90);
    output.position = (-720, -1280);
    let region = arrangement::logical_region(&list, keys[0]).unwrap();
    assert_eq!(
        (region.x, region.y, region.width, region.height),
        (-720.0, -1280.0, 720.0, 1280.0)
    );
}

#[test]
fn display_inventory_preserves_measured_refresh_rates() {
    let list = crate::display_settings::parse_monitors(
        r#"[
        {"name":"DP-5","width":3440,"height":1440,"refreshRate":59.999,"scale":1,
         "availableModes":["3440x1440@60.00Hz","3440x1440@60.00Hz","3440x1440@144.00Hz"]},
        {"name":"DP-6","width":3840,"height":2160,"refreshRate":59.996,"scale":1.5,
         "availableModes":["3840x2160@60.00Hz","3840x2160@60.00Hz"]}
    ]"#,
    )
    .unwrap();
    let outputs: Vec<_> = list.outputs.values().collect();
    assert_eq!(list.modes[outputs[0].current.unwrap()].refresh_rate, 59_999);
    assert_eq!(list.modes[outputs[1].current.unwrap()].refresh_rate, 59_996);
    assert_eq!(outputs[0].modes.len(), 2);
    assert_eq!(outputs[1].modes.len(), 1);
}
