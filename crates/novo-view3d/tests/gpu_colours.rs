//! A model that carries colours is drawn in them; a tint put on afterwards
//! (heat, marks) and the selection still show. Headless GPU: skips without
//! an adapter.

use glam::Vec3;
use novo_view3d::mesh::PartGeometry;
use novo_view3d::render::{Frame, Mode, Quality, Renderer, Tier, ViewTarget, read_rgba};
use novo_view3d::{
    Camera, GeometryKey, Item, ItemId, ItemKind, Look, MeshData, MeshLibrary, PlateFrame, Pose,
    Scene, Shape, ViewPreset, ViewState,
};

const SIZE: (u32, u32) = (256, 192);

fn render(scene: &Scene, library: &MeshLibrary, state: &ViewState) -> Option<Vec<u8>> {
    let instance =
        wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env());
    let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
        power_preference: wgpu::PowerPreference::HighPerformance,
        ..Default::default()
    }))
    .ok()?;
    let (device, queue) =
        pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default())).ok()?;
    let mut renderer = Renderer::new(&device);
    let mut target = ViewTarget::new(&renderer, &device);
    let mut quality = Quality::new(Mode::Interactive, Tier::Discrete);
    quality.scale = 1.0;
    let mut camera = Camera::default();
    camera.set_preset(ViewPreset::Front);
    camera.fit(&scene.bounds(), SIZE.0 as f32 / SIZE.1 as f32);
    let mut encoder = device.create_command_encoder(&Default::default());
    renderer.render(
        &device,
        &queue,
        &mut encoder,
        &mut target,
        &Frame {
            scene,
            state,
            camera: &camera,
            library,
            look: &Look::dark(),
            size_px: SIZE,
            quality,
            overlays: &[],
            overlay_revision: 1,
        },
    );
    queue.submit([encoder.finish()]);
    Some(read_rgba(&device, &queue, &target))
}

fn px(img: &[u8], x: u32, y: u32) -> [u8; 3] {
    let i = ((y * SIZE.0 + x) * 4) as usize;
    [img[i], img[i + 1], img[i + 2]]
}

const KEY: GeometryKey = GeometryKey(77);
const RED: [u8; 3] = [220, 30, 30];
const GREEN: [u8; 3] = [30, 200, 60];

/// A 100 x 100 x 40 block, red on the left half and green on the right.
fn world() -> (Scene, MeshLibrary) {
    let mesh = MeshData::from_painted_boxes(&[
        (
            Vec3::new(-50.0, -50.0, 0.0),
            Vec3::new(0.0, 50.0, 40.0),
            Some(RED),
        ),
        (
            Vec3::new(0.0, -50.0, 0.0),
            Vec3::new(50.0, 50.0, 40.0),
            Some(GREEN),
        ),
    ]);
    assert!(mesh.is_coloured());
    let mut library = MeshLibrary::new();
    library.insert(
        KEY,
        PartGeometry {
            lods: vec![mesh.clone(), mesh],
        },
    );
    let mut scene = Scene::new(PlateFrame {
        width: 100.0,
        height: 100.0,
    });
    scene.push(Item::new(
        ItemId::new(ItemKind::Device, 1),
        Shape::Part(KEY),
        Pose::at(Vec3::new(50.0, 50.0, 0.0)),
        Vec3::new(100.0, 100.0, 40.0),
    ));
    (scene, library)
}

fn near(a: [u8; 3], want: [u8; 3]) -> bool {
    a.iter()
        .zip(want)
        .all(|(&a, w)| (i32::from(a) - i32::from(w)).abs() < 70)
        && (0..3).max_by_key(|&k| a[k]) == (0..3).max_by_key(|&k| want[k])
}

#[test]
fn the_models_own_colours_show_and_a_later_tint_paints_over_them() {
    let (mut scene, library) = world();
    let state = ViewState::default();
    let Some(img) = render(&scene, &library, &state) else {
        println!("no adapter, skipped");
        return;
    };
    let (left, right) = (
        px(&img, SIZE.0 / 2 - 30, SIZE.1 / 2),
        px(&img, SIZE.0 / 2 + 30, SIZE.1 / 2),
    );
    assert!(near(left, RED), "red half expected, got {left:?}");
    assert!(near(right, GREEN), "green half expected, got {right:?}");

    // The builder gave the device family's tint: the model's colours stay.
    scene.items[0].tint = Some([60, 60, 200]);
    scene.items[0].class_tint = Some([60, 60, 200]);
    let img = render(&scene, &library, &state).unwrap();
    assert!(near(px(&img, SIZE.0 / 2 - 30, SIZE.1 / 2), RED));

    // A tint put on afterwards (the heat view) wins over the colours.
    scene.items[0].tint = Some([60, 60, 200]);
    scene.items[0].class_tint = None;
    let img = render(&scene, &library, &state).unwrap();
    let (l, r) = (
        px(&img, SIZE.0 / 2 - 30, SIZE.1 / 2),
        px(&img, SIZE.0 / 2 + 30, SIZE.1 / 2),
    );
    assert!(
        l[2] > l[0] && r[2] > r[0],
        "blue tint expected, got {l:?} {r:?}"
    );
}

#[test]
fn selecting_a_coloured_model_still_shows_in_the_picture() {
    let (scene, library) = world();
    let plain = render(&scene, &library, &ViewState::default());
    let Some(plain) = plain else {
        println!("no adapter, skipped");
        return;
    };
    let mut state = ViewState::default();
    state.selection.insert(ItemId::new(ItemKind::Device, 1));
    let picked = render(&scene, &library, &state).unwrap();
    let at = |img: &[u8]| px(img, SIZE.0 / 2 - 30, SIZE.1 / 2);
    assert_ne!(at(&plain), at(&picked), "selection moves the colour");
    // Still red-ish: a highlight moves the colour, it does not replace it.
    assert!(at(&picked)[0] > at(&picked)[2], "{:?}", at(&picked));
}
