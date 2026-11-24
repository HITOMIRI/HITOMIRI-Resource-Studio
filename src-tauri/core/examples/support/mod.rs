use image::{ImageFormat, Rgba, RgbaImage};
use std::{f32::consts::TAU, io::Cursor, path::Path};
use studio_core::{
    Result,
    audio::{Pcm, encode},
    project::{self, AudioEdit, Kind, Locale, OpenProject, Picture, Project, Title},
};

pub fn studio_example(parent: &Path, kind: Kind) -> Result<OpenProject> {
    let (id, name) = match kind {
        Kind::Hit => ("studio-hits", "Studio Pulse"),
        Kind::System => ("studio-system", "Studio Navigation"),
        Kind::Character => ("studio-character", "Studio Character"),
        Kind::Titles => ("studio-titles", "Studio Titles"),
        Kind::Nameplate => ("studio-nameplate", "Studio Ice"),
        Kind::Voice => ("studio-voice", "Studio Cue Demo"),
    };
    let mut opened = project::create(parent, Project::new(kind, id.into(), name.into()))?;
    let item = &mut opened.project;
    match kind {
        Kind::Hit | Kind::System | Kind::Voice => {
            let sounds: &[(&str, f32, f32, bool)] = match kind {
                Kind::Hit => &[
                    ("tap_default", 540.0, 0.10, false),
                    ("tap_default_jc", 740.0, 0.11, false),
                    ("extap", 1120.0, 0.16, false),
                    ("aircrush", 280.0, 0.21, false),
                    ("slideloop", 200.0, 0.4, true),
                ],
                Kind::System => &[
                    ("touch", 680.0, 0.12, false),
                    ("button_press", 440.0, 0.07, false),
                    ("menu_enter", 540.0, 0.14, false),
                    ("result_clear", 940.0, 0.3, false),
                ],
                _ => &[
                    ("scene_user_box_confirm", 650.0, 0.16, false),
                    ("scene_user_box_confirm_long", 750.0, 0.4, false),
                    ("result_new_record", 450.0, 0.23, false),
                ],
            };
            for &(key, pitch, duration, looping) in sounds {
                let bytes = pulse(pitch, duration, looping)?;
                let asset = project::put_asset(&opened.root, "wav", &bytes)?;
                let loop_frames = looping.then_some([4800, 14400]);
                item.clips.insert(
                    key.into(),
                    AudioEdit {
                        asset,
                        loop_frames,
                        ..Default::default()
                    },
                );
            }
            if kind == Kind::Voice {
                item.long_voice = true;
                item.locales.insert(
                    "en".into(),
                    Locale {
                        name: name.into(),
                        description: "Synthetic cue demonstration".into(),
                        ..Default::default()
                    },
                );
                item.locales.insert(
                    "zh-CN".into(),
                    Locale {
                        name: "Studio 播报示例".into(),
                        description: "合成短音，用于检查语音触发".into(),
                        ..Default::default()
                    },
                );
                item.cover = Some(image(&opened.root, false)?);
            }
        }
        Kind::Character => {
            item.category = "Studio".into();
            let first = image(&opened.root, true)?;
            let second = image(&opened.root, false)?;
            for (index, picture) in [first, second].into_iter().enumerate() {
                let form = if index == 0 {
                    &mut item.forms[0]
                } else {
                    item.forms.push(Default::default());
                    item.forms.last_mut().unwrap()
                };
                for (tag, names) in [
                    ("ja", ["アオ", "アオ・プリズム"]),
                    ("en", ["Aoi", "Aoi Prism"]),
                    ("zh-CN", ["青", "青·棱镜"]),
                ] {
                    form.locales.insert(
                        tag.into(),
                        Locale {
                            name: names[index].into(),
                            illustrator: "Studio".into(),
                            ..Default::default()
                        },
                    );
                }
                for key in ["sm", "md", "lg"] {
                    form.pictures.insert(key.into(), picture.clone());
                }
            }
        }
        Kind::Titles => {
            item.titles = vec![
                Title {
                    id: "studio_first_export".into(),
                    rarity: 2,
                    text: "FIRST EXPORT".into(),
                    description: "A Studio sample title.".into(),
                },
                Title {
                    id: "studio_prism".into(),
                    rarity: 5,
                    text: "棱镜制造者".into(),
                    description: "可在资源制作工具中继续编辑。".into(),
                },
            ];
        }
        Kind::Nameplate => item.cover = Some(image(&opened.root, false)?),
    }
    project::save(&opened.root, item)?;
    Ok(opened)
}

pub fn pulse(pitch: f32, seconds: f32, looping: bool) -> Result<Vec<u8>> {
    let rate = 48000;
    let length = (rate as f32 * seconds).round() as usize;
    let samples = (0..length)
        .map(|index| {
            let time = index as f32 / rate as f32;
            let envelope = if looping {
                0.25 * (time / 0.01).min(1.0)
            } else {
                0.44 * (time / 0.005).min(1.0)
                    * ((length - index - 1) as f32 / (length - 1) as f32).powi(3)
            };
            (TAU * pitch * time).sin() * envelope
        })
        .collect();
    encode(&Pcm {
        rate,
        channels: 1,
        samples,
    })
}

fn image(root: &Path, character: bool) -> Result<Picture> {
    let mut canvas = RgbaImage::new(576, 540);
    for (x, y, pixel) in canvas.enumerate_pixels_mut() {
        let inside =
            ((x as f32 - 288.0) / 230.0).powi(2) + ((y as f32 - 270.0) / 220.0).powi(2) < 1.0;
        let diagonal = (x + y) % 132;
        let color = if character && !inside {
            [0, 0, 0, 0]
        } else if diagonal < 12 {
            [103, 195, 220, 255]
        } else if diagonal < 35 {
            [173, 231, 245, 255]
        } else if character && (x > 230 && x < 340) && (y > 180 && y < 345) {
            [21, 62, 104, 255]
        } else {
            [220 - (y / 16) as u8, 244 - (x / 32) as u8, 253, 255]
        };
        *pixel = Rgba(color);
    }
    let mut png = Cursor::new(Vec::new());
    canvas.write_to(&mut png, ImageFormat::Png)?;
    Ok(Picture {
        asset: project::put_asset(root, "png", png.get_ref())?,
        ..Default::default()
    })
}
