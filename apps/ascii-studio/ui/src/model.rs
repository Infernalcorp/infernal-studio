//! Modelo de documento: celdas ASCII, capas, selección e historial.
//!
//! La unidad mínima es la celda: carácter + color de tinta + fondo + opacidad.
//! Un documento es una pila de capas del mismo tamaño; la última es la de arriba.

use serde::{Deserialize, Serialize};

pub type Rgb = [u8; 3];

pub const BLACK: Rgb = [0, 0, 0];
pub const WHITE: Rgb = [255, 255, 255];

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Cell {
    /// Carácter visible. El espacio se considera celda vacía.
    pub ch: char,
    /// Color de la tinta.
    pub fg: Rgb,
    /// Color de fondo de la celda.
    pub bg: Rgb,
    /// Opacidad del carácter (0 = no se dibuja).
    pub a: u8,
    /// Opacidad del fondo (0 = fondo transparente).
    pub ba: u8,
}

impl Default for Cell {
    fn default() -> Self {
        Self {
            ch: ' ',
            fg: WHITE,
            bg: BLACK,
            a: 0,
            ba: 0,
        }
    }
}

impl Cell {
    pub fn glyph(ch: char, fg: Rgb) -> Self {
        Self {
            ch,
            fg,
            bg: BLACK,
            a: 255,
            ba: 0,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.a == 0 || self.ch == ' '
    }

    pub fn clear(&mut self) {
        *self = Cell::default();
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum Blend {
    #[default]
    Normal,
    Multiply,
    Screen,
    Overlay,
    Add,
    Lighten,
    Darken,
}

impl Blend {
    pub const ALL: [Blend; 7] = [
        Blend::Normal,
        Blend::Multiply,
        Blend::Screen,
        Blend::Overlay,
        Blend::Add,
        Blend::Lighten,
        Blend::Darken,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Blend::Normal => "Normal",
            Blend::Multiply => "Multiplicar",
            Blend::Screen => "Trama",
            Blend::Overlay => "Superponer",
            Blend::Add => "Trama lineal",
            Blend::Lighten => "Aclarar",
            Blend::Darken => "Oscurecer",
        }
    }

    pub fn canvas_op(self) -> &'static str {
        match self {
            Blend::Normal => "source-over",
            Blend::Multiply => "multiply",
            Blend::Screen => "screen",
            Blend::Overlay => "overlay",
            Blend::Add => "lighter",
            Blend::Lighten => "lighten",
            Blend::Darken => "darken",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Layer {
    pub id: u64,
    pub name: String,
    pub visible: bool,
    pub locked: bool,
    pub opacity: f32,
    pub blend: Blend,
    pub cells: Vec<Cell>,
}

impl Layer {
    pub fn new(id: u64, name: impl Into<String>, width: usize, height: usize) -> Self {
        Self {
            id,
            name: name.into(),
            visible: true,
            locked: false,
            opacity: 1.0,
            blend: Blend::Normal,
            cells: vec![Cell::default(); width * height],
        }
    }

    pub fn at(&self, x: usize, y: usize, w: usize) -> Cell {
        self.cells.get(y * w + x).copied().unwrap_or_default()
    }

    pub fn set(&mut self, x: usize, y: usize, w: usize, cell: Cell) {
        if let Some(slot) = self.cells.get_mut(y * w + x) {
            *slot = cell;
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Doc {
    pub name: String,
    pub width: usize,
    pub height: usize,
    pub layers: Vec<Layer>,
    pub active: usize,
    pub bg: Rgb,
    pub aspect: f32,
    pub next_id: u64,
}

impl Doc {
    pub fn new(width: usize, height: usize) -> Self {
        let width = width.max(4);
        let height = height.max(4);
        let mut doc = Self {
            name: "Sin título".into(),
            width,
            height,
            layers: Vec::new(),
            active: 0,
            bg: BLACK,
            aspect: 0.72,
            next_id: 1,
        };
        doc.add_layer("Fondo");
        doc
    }

    pub fn is_empty(&self) -> bool {
        self.layers.is_empty()
    }

    pub fn add_layer(&mut self, name: &str) -> usize {
        let id = self.next_id;
        self.next_id += 1;
        let layer = Layer::new(id, name, self.width, self.height);
        let at = (self.active + 1).min(self.layers.len());
        self.layers.insert(at, layer);
        self.active = at;
        at
    }

    pub fn duplicate_layer(&mut self, index: usize) -> usize {
        if let Some(src) = self.layers.get(index).cloned() {
            let id = self.next_id;
            self.next_id += 1;
            let mut copy = src;
            copy.id = id;
            copy.name = format!("{} copia", copy.name);
            let at = (index + 1).min(self.layers.len());
            self.layers.insert(at, copy);
            self.active = at;
            at
        } else {
            self.active
        }
    }

    pub fn remove_layer(&mut self, index: usize) {
        if self.layers.len() > 1 && index < self.layers.len() {
            self.layers.remove(index);
            if self.active >= self.layers.len() {
                self.active = self.layers.len() - 1;
            }
        }
    }

    pub fn active_layer(&self) -> Option<&Layer> {
        self.layers.get(self.active)
    }

    pub fn active_layer_mut(&mut self) -> Option<&mut Layer> {
        self.layers.get_mut(self.active)
    }

    pub fn merge_down(&mut self, index: usize) -> bool {
        if index == 0 || index >= self.layers.len() {
            return false;
        }
        let top = self.layers[index].clone();
        let below = &mut self.layers[index - 1];
        for y in 0..self.height {
            for x in 0..self.width {
                let c = top.at(x, y, self.width);
                if c.a > 0 {
                    below.set(x, y, self.width, c);
                }
            }
        }
        self.layers.remove(index);
        self.active = index - 1;
        true
    }

    pub fn flatten(&mut self) {
        let mut out = Layer::new(self.next_id, "Aplanado", self.width, self.height);
        self.next_id += 1;
        for y in 0..self.height {
            for x in 0..self.width {
                if let Some(c) = self.composite(x, y) {
                    out.set(x, y, self.width, c);
                }
            }
        }
        self.layers = vec![out];
        self.active = 0;
    }

    /// Celda visible superior en una coordenada (sin aplicar mezclas de color).
    pub fn composite(&self, x: usize, y: usize) -> Option<Cell> {
        for layer in self.layers.iter().rev() {
            if !layer.visible || layer.opacity <= 0.01 {
                continue;
            }
            let c = layer.at(x, y, self.width);
            if !c.is_empty() {
                return Some(c);
            }
        }
        None
    }

    pub fn color_at(&self, x: usize, y: usize) -> Rgb {
        self.composite(x, y).map(|c| c.fg).unwrap_or(self.bg)
    }

    pub fn resize(&mut self, width: usize, height: usize) {
        let width = width.max(4);
        let height = height.max(4);
        for layer in &mut self.layers {
            let mut next = vec![Cell::default(); width * height];
            for y in 0..height.min(self.height) {
                for x in 0..width.min(self.width) {
                    next[y * width + x] = layer.at(x, y, self.width);
                }
            }
            layer.cells = next;
        }
        self.width = width;
        self.height = height;
    }

    pub fn selected_count(&self, mask: &[u8]) -> usize {
        mask.iter().filter(|v| **v > 0).count()
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Selection {
    pub mask: Vec<u8>,
    pub active: bool,
}

impl Selection {
    pub fn new(width: usize, height: usize) -> Self {
        Self {
            mask: vec![0; width * height],
            active: false,
        }
    }

    pub fn reset(&mut self, width: usize, height: usize) {
        self.mask = vec![0; width * height];
        self.active = false;
    }

    pub fn contains(&self, x: usize, y: usize, w: usize) -> bool {
        !self.active || self.mask.get(y * w + x).copied().unwrap_or(0) > 0
    }

    pub fn select_all(&mut self) {
        self.mask.iter_mut().for_each(|v| *v = 255);
        self.active = true;
    }

    pub fn clear(&mut self) {
        self.mask.iter_mut().for_each(|v| *v = 0);
        self.active = false;
    }

    pub fn invert(&mut self) {
        self.mask.iter_mut().for_each(|v| *v = 255 - *v);
        self.active = true;
    }

    pub fn bounds(&self, width: usize, height: usize) -> Option<(usize, usize, usize, usize)> {
        if !self.active {
            return None;
        }
        let (mut x0, mut y0, mut x1, mut y1) = (usize::MAX, usize::MAX, 0, 0);
        for y in 0..height {
            for x in 0..width {
                if self.mask[y * width + x] > 0 {
                    x0 = x0.min(x);
                    y0 = y0.min(y);
                    x1 = x1.max(x);
                    y1 = y1.max(y);
                }
            }
        }
        (x0 != usize::MAX).then_some((x0, y0, x1, y1))
    }

    /// Cierra huecos pequeños: dilata y luego contrae `radius` celdas.
    pub fn smooth(&mut self, width: usize, height: usize, radius: usize) {
        if !self.active || radius == 0 {
            return;
        }
        let mut mask = self.mask.clone();
        for _ in 0..radius {
            mask = dilate(&mask, width, height);
        }
        for _ in 0..radius {
            mask = erode(&mask, width, height);
        }
        self.mask = mask;
    }

    pub fn feather(&mut self, width: usize, height: usize, radius: usize) {
        if !self.active || radius == 0 {
            return;
        }
        // Desenfoque de caja sobre la máscara, suficiente para suavizar bordes.
        let mut current = self.mask.clone();
        for _ in 0..radius {
            let mut next = current.clone();
            for y in 0..height {
                for x in 0..width {
                    let mut sum = 0u32;
                    let mut n = 0u32;
                    for dy in -1i32..=1 {
                        for dx in -1i32..=1 {
                            let nx = x as i32 + dx;
                            let ny = y as i32 + dy;
                            if nx >= 0 && ny >= 0 && (nx as usize) < width && (ny as usize) < height
                            {
                                sum += current[ny as usize * width + nx as usize] as u32;
                                n += 1;
                            }
                        }
                    }
                    next[y * width + x] = (sum / n.max(1)) as u8;
                }
            }
            current = next;
        }
        self.mask = current;
    }
}

pub fn dilate(mask: &[u8], width: usize, height: usize) -> Vec<u8> {
    let mut out = mask.to_vec();
    for y in 0..height {
        for x in 0..width {
            if mask[y * width + x] > 0 {
                for dy in -1i32..=1 {
                    for dx in -1i32..=1 {
                        let nx = x as i32 + dx;
                        let ny = y as i32 + dy;
                        if nx >= 0 && ny >= 0 && (nx as usize) < width && (ny as usize) < height {
                            out[ny as usize * width + nx as usize] = 255;
                        }
                    }
                }
            }
        }
    }
    out
}

pub fn erode(mask: &[u8], width: usize, height: usize) -> Vec<u8> {
    let mut out = mask.to_vec();
    for y in 0..height {
        for x in 0..width {
            if mask[y * width + x] == 0 {
                continue;
            }
            let mut keep = true;
            for dy in -1i32..=1 {
                for dx in -1i32..=1 {
                    let nx = x as i32 + dx;
                    let ny = y as i32 + dy;
                    if nx < 0 || ny < 0 || (nx as usize) >= width || (ny as usize) >= height {
                        continue;
                    }
                    if mask[ny as usize * width + nx as usize] == 0 {
                        keep = false;
                    }
                }
            }
            if !keep {
                out[y * width + x] = 0;
            }
        }
    }
    out
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Snapshot {
    pub label: String,
    pub doc: Doc,
    pub selection: Selection,
}

#[derive(Default)]
pub struct History {
    undo: Vec<Snapshot>,
    redo: Vec<Snapshot>,
    pub limit: usize,
}

impl History {
    pub fn new() -> Self {
        Self {
            undo: Vec::new(),
            redo: Vec::new(),
            limit: 40,
        }
    }

    pub fn record(&mut self, label: &str, doc: &Doc, selection: &Selection) {
        self.undo.push(Snapshot {
            label: label.into(),
            doc: doc.clone(),
            selection: selection.clone(),
        });
        if self.undo.len() > self.limit.max(4) {
            self.undo.remove(0);
        }
        self.redo.clear();
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    pub fn undo_labels(&self) -> Vec<String> {
        self.undo.iter().rev().map(|s| s.label.clone()).collect()
    }

    pub fn redo_labels(&self) -> Vec<String> {
        self.redo.iter().rev().map(|s| s.label.clone()).collect()
    }

    pub fn undo(&mut self, doc: &mut Doc, selection: &mut Selection) -> Option<String> {
        let snap = self.undo.pop()?;
        self.redo.push(Snapshot {
            label: snap.label.clone(),
            doc: doc.clone(),
            selection: selection.clone(),
        });
        *doc = snap.doc;
        *selection = snap.selection;
        Some(snap.label)
    }

    pub fn redo(&mut self, doc: &mut Doc, selection: &mut Selection) -> Option<String> {
        let snap = self.redo.pop()?;
        self.undo.push(Snapshot {
            label: snap.label.clone(),
            doc: doc.clone(),
            selection: selection.clone(),
        });
        *doc = snap.doc;
        *selection = snap.selection;
        Some(snap.label)
    }

    pub fn step_to(
        &mut self,
        doc: &mut Doc,
        selection: &mut Selection,
        steps: usize,
    ) -> Option<String> {
        let mut label = None;
        for _ in 0..steps {
            label = self.undo(doc, selection);
        }
        label
    }
}
