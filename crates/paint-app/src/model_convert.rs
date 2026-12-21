//! Background model export. Keep file dialogs separate from drawing save/open.
use crate::{
    files::{self, Answer, Ask},
    i18n::{tr, trf},
    FittedWindow as _,
};
use eframe::egui;
use paint_3d::{Model, Scene, MODEL_OUT};
use std::{
    path::{Path, PathBuf},
    sync::{
        mpsc::{self, Receiver},
        Arc,
    },
};

#[derive(Clone)]
enum Source {
    File(PathBuf),
    Selected(Arc<Model>),
    Scene(Arc<(Scene, Vec<Arc<Model>>)>),
}

#[derive(Default)]
pub(crate) struct Converter {
    open: bool,
    source: Option<Source>,
    scene: Option<Source>,
    posed: bool,
    format: usize,
    pending: Option<files::Pending>,
    job: Option<Receiver<String>>,
    message: String,
}

fn convert(source: Source, dst: &Path, ext: &str) -> Result<(), String> {
    let model = match source {
        Source::File(path) => Arc::new(paint_formats::model_convert::load(&path)?),
        Source::Selected(m) => m,
        Source::Scene(s) => {
            Arc::new(paint_3d::render::bake(&s.0, &s.1).map_err(|e| e.to_string())?)
        }
    };
    let stem = dst.file_stem().unwrap_or_default().to_string_lossy();
    let output = if ext == "zip" {
        vec![(
            String::new(),
            paint_formats::model_convert::obj_zip(&model)?,
        )]
    } else {
        paint_3d::export::encode(&model, ext, &stem).map_err(|e| e.to_string())?
    };
    #[cfg(target_os = "android")]
    paint_core::io::write_atomic(dst, &output[0].1).map_err(|e| e.to_string())?;
    #[cfg(not(target_os = "android"))]
    paint_formats::model_convert::write_new(dst, &output)?;
    files::saf_flush(dst)
}

impl Converter {
    fn busy(&self) -> bool {
        self.pending.is_some() || self.job.is_some()
    }
    pub fn open_file(&mut self, ctx: &egui::Context) {
        self.open = true;
        if !self.busy() {
            self.pending = Some(files::ask_convert(ctx));
        }
    }
    pub fn open_editor(&mut self, m: Arc<Model>, scene: Scene, models: Vec<Arc<Model>>) {
        self.open = true;
        if self.busy() {
            return;
        }
        self.message.clear();
        self.source = Some(Source::Selected(m));
        self.scene = Some(Source::Scene(Arc::new((scene, models))));
        self.posed = false;
    }
    fn start(&mut self, ctx: &egui::Context, path: PathBuf, ext: &'static str) {
        let Some(src) = (if self.posed {
            &self.scene
        } else {
            &self.source
        })
        .clone() else {
            return;
        };
        let dst = files::with_ext(path, ext);
        let (tx, rx) = mpsc::channel();
        self.job = Some(rx);
        self.message.clear();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let result = std::panic::catch_unwind(|| convert(src, &dst, ext))
                .unwrap_or_else(|_| Err(tr("сбой при разборе файла").into()));
            let name = files::display_path(&dst);
            let _ = tx.send(match result {
                Ok(()) => trf("Сохранено: {0}", &[&name]),
                Err(e) => trf("Не удалось сохранить {0}: {1}", &[&name, &e]),
            });
            ctx.request_repaint();
        });
    }
    pub fn ui(&mut self, ctx: &egui::Context) -> Option<String> {
        let mut status = None;
        if let Some(ans) = self.pending.as_ref().and_then(files::Pending::poll) {
            let ask = self.pending.take().unwrap().ask;
            match (ask, ans) {
                (Ask::Open, Answer::Path(path)) => {
                    self.source = Some(Source::File(path));
                    self.scene = None;
                    self.posed = false;
                    self.message.clear();
                }
                (Ask::Export(ext), Answer::Path(path)) => self.start(ctx, path, ext),
                (_, Answer::Unavailable) => {
                    self.message = tr("Окно выбора файла недоступно; перетащите файл в окно").into()
                }
                _ => (),
            }
        }
        if let Some(rx) = &self.job {
            match rx.try_recv() {
                Err(mpsc::TryRecvError::Empty) => {
                    ctx.request_repaint_after(std::time::Duration::from_millis(150))
                }
                r => {
                    self.job = None;
                    self.message = r.unwrap_or_else(|_| tr("сбой при разборе файла").into());
                    status = Some(self.message.clone())
                }
            }
        }
        if !self.open {
            return status;
        }
        let mut open = true;
        egui::Window::new(crate::mobile_title(ctx, tr("Конвертер 3D…")))
            .id(egui::Id::new("model_convert"))
            .open(&mut open)
            .default_width(350.)
            .show_fitted(ctx, |ui| {
                ui.add_enabled_ui(!self.busy(), |ui| {
                    if ui.button(tr("Открыть…")).clicked() {
                        self.open_file(ctx)
                    }
                    let Some(src) = &self.source else {
                        ui.weak("GLB · glTF · VRM · OBJ · FBX · DAE · PMX · PLY · STL · CLIP");
                        return;
                    };
                    let stem = match src {
                        Source::File(p) => {
                            ui.label(files::display_path(p));
                            p.file_stem()
                                .unwrap_or_default()
                                .to_string_lossy()
                                .into_owned()
                        }
                        _ => {
                            ui.radio_value(
                                &mut self.posed,
                                false,
                                tr("Исходная модель выбранного предмета"),
                            );
                            ui.radio_value(
                                &mut self.posed,
                                true,
                                tr("Вся видимая сцена в текущей позе"),
                            );
                            if self.posed { "scene" } else { "model" }.into()
                        }
                    };
                    ui.horizontal_wrapped(|ui| {
                        ui.label(tr("Модели 3D в"));
                        for (i, e) in MODEL_OUT.iter().enumerate() {
                            ui.selectable_value(&mut self.format, i, e.to_uppercase());
                        }
                    });
                    let ext = MODEL_OUT[self.format];
                    if !self.posed {
                        ui.weak(tr("модель — в позе покоя: анимации не переносятся"));
                    }
                    if !matches!(ext, "glb" | "gltf" | "obj") {
                        ui.weak(tr("Только геометрия без материалов и скелета"));
                    } else if ext == "obj" {
                        ui.weak("OBJ + MTL + PNG");
                    } else if !self.posed {
                        ui.weak(tr("Скелет, морфы и текстуры при наличии"));
                    }
                    if self.posed {
                        ui.weak(tr("Без скелета и анимации"));
                    }
                    if ext == "fbx" {
                        ui.weak("FBX 7.4 ASCII");
                    }
                    let ext = if cfg!(target_os = "android") && ext == "obj" {
                        ui.label("ZIP");
                        "zip"
                    } else {
                        ext
                    };
                    if ui.button(tr("Преобразовать")).clicked() {
                        self.pending = Some(files::ask(
                            Ask::Export(ext),
                            Path::new(&format!("{stem}-converted.{ext}")),
                            ctx,
                        ));
                    }
                });
                if self.job.is_some() {
                    ui.spinner();
                }
                if !self.message.is_empty() {
                    ui.label(&self.message);
                }
            });
        self.open = open;
        status
    }
}
