//! Aba "Músicas": o papel de parede de cada musica.
use super::*;
use crate::musicas::{self, txt};

#[derive(Default)]
pub struct Mus { l: Vec<Value>, hl: Option<std::time::SystemTime>, rec: Value, hr: Option<std::time::SystemTime>, leu: bool, alvo: Option<(String, String)>, todas: bool, busca: String, modo: usize, link: String, pc: Option<Vec<Value>> }
pub enum MMsg { NoPc(Vec<Value>), Mini, Pronto(String, String, Result<std::path::PathBuf, String>) }

impl App {
    fn mus_ler(&mut self) {
        let (a, b) = (musicas::hora(), musicas::hora_rec());
        if !self.mus.leu || a != self.mus.hl { self.mus.l = musicas::lista(); self.mus.hl = a; }
        if !self.mus.leu || b != self.mus.hr { self.mus.rec = musicas::recentes(); self.mus.hr = b; }
        self.mus.leu = true;
    }
    pub fn mus_sair(&mut self) { self.mus.alvo = None; self.mus.leu = false; }
    fn mus_capa(&self, u: &mut Ui, q: R, t: &str, a: &str) { let c = musicas::capa(t, a); if !c.is_file() || !u.foto(&c.to_string_lossy(), q, 8.0) { u.ret(q, 8.0, Cor(BR, 0.08)); u.ico(q.x + q.w / 2.0, q.y + q.h / 2.0, q.h * 0.42, ic::MUSIC, Cor(BR, 0.45)); } }
    fn mus_pedir(&mut self, t: &str, a: &str, todas: bool) { self.mus.alvo = Some((t.into(), a.into())); self.mus.todas = todas && !a.is_empty(); self.mus.busca.clear(); self.outra = true; }

    pub fn p_musicas(&mut self, u: &mut Ui, x: f32, mut y: f32, w: f32) -> f32 {
        if !self.mus.leu || self.volta % 20 == 0 { self.mus_ler(); }
        if self.mus.alvo.is_some() { return self.mus_escolher(u, x, y, w); }
        u.carga = 3;
        let agora = self.mus.rec["agora"].clone();
        let (t, a) = (txt(&agora, "titulo"), txt(&agora, "artista"));
        let tem = self.ligada && !t.is_empty();
        y = self.rotulo(u, x, y, "Tocando agora");
        self.cartao(u, x, y, w, 88.0);
        if tem {
            self.mus_capa(u, r(x + 14.0, y + 14.0, 60.0, 60.0), &t, &a);
            let i = musicas::achar(&self.mus.l, &t, &a);
            let d = match i { Some(i) => format!("Papel: {}", txt(&self.mus.l[i], "nome")), None if crate::midia::tem_clipe(&t, &a) => "Papel: videoclipe sincronizado".into(), None => "Sem papel próprio".into() };
            let l = w - 88.0 - if i.is_some() { 240.0 } else { 160.0 };
            u.txt(r(x + 88.0, y + 15.0, l, 20.0), &t, 14.0, 600, Cor(BR, 0.96), Al::E);
            u.txt(r(x + 88.0, y + 35.0, l, 18.0), &a, 12.0, 400, Cor(BR, 0.6), Al::E);
            u.txt(r(x + 88.0, y + 55.0, l, 18.0), &d, 12.0, 500, if i.is_some() { Cor(acento(), 1.0) } else { Cor(BR, 0.45) }, Al::E);
            if u.botao(r(x + w - 144.0, y + 28.0, 130.0, 32.0), if i.is_some() { "Trocar papel" } else { "Escolher papel" }, 1, true) { self.mus_pedir(&t, &a, false); }
            if let Some(i) = i { if u.botao(r(x + w - 222.0, y + 28.0, 70.0, 32.0), "Tirar", 0, true) { musicas::tirar(i); self.mus.leu = false; } }
        } else { u.txt(r(x + 16.0, y, w - 32.0, 88.0), if self.ligada { "Dê play numa música no Spotify, YouTube ou outro player" } else { "Ligue a barra para o papel acompanhar a música" }, 13.0, 500, Cor(BR, 0.55), Al::C); }
        y += 106.0;
        if !self.mus.l.is_empty() {
            y = self.rotulo(u, x, y, "Com papel próprio");
            let l = self.mus.l.clone();
            self.cartao(u, x, y, w, 64.0 * l.len() as f32);
            for (k, v) in l.iter().enumerate() {
                let q = r(x, y + 64.0 * k as f32, w, 64.0);
                if q.y > 1600.0 || q.y < -70.0 { continue; }
                if k > 0 { u.ret(r(x + 16.0, q.y, w - 16.0, 1.0), 0.0, Cor(BR, 0.055)); }
                let (t, a, p, todas) = (txt(v, "titulo"), txt(v, "artista"), txt(v, "previa"), v["todas"] == true);
                let f = r(x + 14.0, q.y + 9.0, 82.0, 46.0);
                if p.is_empty() || !u.foto(&p, f, 7.0) { u.ret(f, 7.0, Cor(BR, 0.08)); u.ico(f.x + 41.0, f.y + 23.0, 18.0, ic::IMAGEM, Cor(BR, 0.4)); }
                let sumiu = self.volta % 40 < 2 && !std::path::Path::new(&txt(v, "arq")).is_file();
                u.txt(r(x + 110.0, q.y + 13.0, w - 290.0, 20.0), if todas { &a } else { &t }, 13.0, 500, Cor(BR, 0.95), Al::E);
                let d = if sumiu { "O arquivo do papel não está mais no PC".to_string() } else if todas { format!("Todas do artista · {}", txt(v, "nome")) } else if a.is_empty() { txt(v, "nome") } else { format!("{a} · {}", txt(v, "nome")) };
                u.txt(r(x + 110.0, q.y + 32.0, w - 290.0, 18.0), &d, 11.5, 400, Cor(BR, 0.55), Al::E);
                if u.botao(r(x + w - 84.0, q.y + 17.0, 70.0, 30.0), "Tirar", 0, true) { musicas::tirar(k); self.mus.leu = false; }
                if u.botao(r(x + w - 164.0, q.y + 17.0, 72.0, 30.0), "Trocar", 0, true) { self.mus_pedir(&t, &a, todas); }
            }
            y += 64.0 * l.len() as f32 + 18.0;
        }
        let rec: Vec<Value> = self.mus.rec["lista"].as_array().into_iter().flatten().filter(|v| { let (a, b) = (txt(v, "titulo"), txt(v, "artista")); !(tem && a == t) && musicas::achar(&self.mus.l, &a, &b).is_none() }).take(12).cloned().collect();
        if !rec.is_empty() {
            y = self.rotulo(u, x, y, "Tocaram há pouco");
            self.cartao(u, x, y, w, 58.0 * rec.len() as f32);
            for (k, v) in rec.iter().enumerate() {
                let q = r(x, y + 58.0 * k as f32, w, 58.0);
                if q.y > 1600.0 || q.y < -60.0 { continue; }
                if k > 0 { u.ret(r(x + 16.0, q.y, w - 16.0, 1.0), 0.0, Cor(BR, 0.055)); }
                let (t, a) = (txt(v, "titulo"), txt(v, "artista"));
                self.mus_capa(u, r(x + 14.0, q.y + 9.0, 40.0, 40.0), &t, &a);
                u.txt(r(x + 68.0, q.y + 10.0, w - 200.0, 20.0), &t, 13.0, 500, Cor(BR, 0.95), Al::E);
                u.txt(r(x + 68.0, q.y + 29.0, w - 200.0, 18.0), &a, 11.5, 400, Cor(BR, 0.55), Al::E);
                if u.botao(r(x + w - 104.0, q.y + 14.0, 90.0, 30.0), "Escolher", 0, true) { self.mus_pedir(&t, &a, false); }
            }
            y += 58.0 * rec.len() as f32 + 18.0;
        }
        y = self.rotulo(u, x, y, "Como funciona");
        y = self.chaves(u, x, y, w, &[("clipes", true, None, "Papel de parede acompanha a música", "Entra e sai devagar, por cima do seu papel")]);
        y = self.segs(u, x, y, w, &[
            ("musica_pausa", "Música pausada", "Quando volta o seu papel de parede", &[("20", "Após 20 s"), ("0", "Na hora"), ("nunca", "Só ao acabar")]),
            ("clipe_onde", "Videoclipe da pasta", "Para músicas que têm vídeo na pasta clipes", &[("papel", "Papel de parede"), ("janela", "Janelinha")]),
        ]);
        y
    }
    fn mus_escolher(&mut self, u: &mut Ui, x: f32, mut y: f32, w: f32) -> f32 {
        let Some((t, a)) = self.mus.alvo.clone() else { return y };
        self.cartao(u, x, y, w, 72.0);
        self.mus_capa(u, r(x + 14.0, y + 12.0, 48.0, 48.0), &t, &a);
        let so = t.is_empty(); // veio de uma escolha do artista todo
        u.txt(r(x + 76.0, y + 17.0, w - 440.0, 20.0), if self.mus.todas { &a } else { &t }, 14.0, 600, Cor(BR, 0.96), Al::E);
        u.txt(r(x + 76.0, y + 37.0, w - 440.0, 18.0), if self.mus.todas { "Todas as músicas deste artista" } else { &a }, 12.0, 400, Cor(BR, 0.6), Al::E);
        if u.botao(r(x + w - 104.0, y + 20.0, 90.0, 32.0), "Cancelar", 0, true) { self.mus.alvo = None; self.outra = true; return y + 72.0; }
        if !a.is_empty() && !so { if let Some(k) = u.seg(id("mus_quais"), x + w - 116.0, y + 21.0, &["Esta música", "Todas do artista"], self.mus.todas as usize) { self.mus.todas = k == 1; } }
        y += 90.0;
        if !self.mus.todas && !so {
            let lg = u.larg("Papel de parede", 12.0, 500) + u.larg("Videoclipe", 12.0, 500) + 52.0;
            if let Some(k) = u.seg(id("mus_modo"), x + lg, y, &["Papel de parede", "Videoclipe"], self.mus.modo) { self.mus.modo = k; }
            y += 46.0;
            if self.mus.modo == 1 { return self.mus_clipe(u, x, y, w, &t, &a); }
        }
        let Some(l) = self.papeis.clone() else { u.txt(r(x, y, w, 60.0), "Procurando...", 13.0, 500, Cor(BR, 0.55), Al::C); return y + 60.0 };
        let l: Vec<papel::Papel> = l.into_iter().filter(|p| p.tipo != papel::Tipo::Pagina).collect();
        let mut b = std::mem::take(&mut self.mus.busca);
        u.campo(id("mus_busca"), r(x, y - 3.0, 260.0, 34.0), &mut b, "Buscar papel", Some(ic::LUPA));
        self.mus.busca = b;
        let (nm, nw) = (l.iter().filter(|p| !p.we).count(), l.iter().filter(|p| p.we).count());
        if let Some(k) = u.seg(id("filtro"), x + w, y, &["Todos", &format!("Meus ({nm})"), &format!("Wallpaper Engine ({nw})")], self.filtro) { self.filtro = k; }
        y += 44.0;
        let q = self.mus.busca.trim().to_lowercase();
        let f = self.filtro;
        let g: Vec<&papel::Papel> = l.iter().filter(|p| match f { 1 => !p.we, 2 => p.we, _ => true } && (q.is_empty() || p.nome.to_lowercase().contains(&q))).collect();
        if g.is_empty() { self.cartao(u, x, y, w, 76.0); u.txt(r(x + 16.0, y, w - 32.0, 76.0), "Nenhum papel aqui", 13.0, 500, Cor(BR, 0.55), Al::C); return y + 76.0; }
        let tem = musicas::achar(&self.mus.l, &t, &a).map(|i| txt(&self.mus.l[i], "arq")).unwrap_or_default();
        let (toque, y) = self.grade(u, x, y, w, &g, &tem, true);
        if let Some(p) = toque {
            let todas = self.mus.todas;
            match musicas::definir(if todas { "" } else { &t }, &a, todas, &p) {
                Ok(()) => { self.dizer(format!("{} toca com {}", p.nome, if todas { &a } else { &t }), true); self.mus.alvo = None; self.mus.leu = false; self.outra = true; }
                Err(e) => self.dizer(format!("Não deu: {e}"), false),
            }
        }
        y
    }
    pub fn mus_chegou(&mut self, m: MMsg) {
        match m {
            MMsg::NoPc(l) => self.mus.pc = Some(l),
            MMsg::Mini => self.refoto = true,
            MMsg::Pronto(t, a, r) => { self.ocupado = None; match r { Ok(p) => self.mus_por(&t, &a, &p), Err(e) => self.dizer(format!("Não deu: {e}"), false) } }
        }
    }
    fn mus_por(&mut self, t: &str, a: &str, p: &std::path::Path) {
        musicas::definir_clipe(t, a, p);
        let v = json!({"arq": p.to_string_lossy(), "mini": crate::yt::mini(p).to_string_lossy()});
        let q = p.to_path_buf();
        self.cor.fundo(move |c| { crate::yt::minis(&[v], || c.manda(Msg::Mus(MMsg::Mini))); crate::som::do_video(&q); });
        self.dizer(format!("Videoclipe de {t} pronto. Entra quando a música tocar"), true);
        (self.mus.alvo, self.mus.leu, self.mus.pc) = (None, false, None);
        self.outra = true;
    }
    /// Tres jeitos de por o clipe: link do YouTube, um arquivo ou um video que ja esta no PC.
    fn mus_clipe(&mut self, u: &mut Ui, x: f32, mut y: f32, w: f32, t: &str, a: &str) -> f32 {
        let livre = self.ocupado.is_none();
        self.cartao(u, x, y, w, 108.0);
        u.txt(r(x + 16.0, y + 10.0, w - 32.0, 20.0), "Do YouTube", 13.0, 600, Cor(BR, 0.95), Al::E);
        u.txt(r(x + 16.0, y + 29.0, w - 32.0, 18.0), "Cole o link do clipe. Ele é baixado em até 1080p e entra mudo, no ponto certo da música", 12.0, 400, Cor(BR, 0.55), Al::E);
        let mut l = std::mem::take(&mut self.mus.link);
        let e = u.campo(id("mus_link"), r(x + 14.0, y + 59.0, w - 330.0, 36.0), &mut l, "https://www.youtube.com/watch?v=...", Some(ic::GLOBO));
        if u.botao(r(x + w - 306.0, y + 60.0, 74.0, 34.0), "Colar", 0, livre) { match colado().filter(|c| crate::yt::codigo(c).is_some()) { Some(c) => l = c, None => self.dizer("Copie o link de um vídeo do YouTube primeiro".into(), false) } }
        if u.botao(r(x + w - 224.0, y + 60.0, 92.0, 34.0), "Procurar", 0, true) { crate::acoes::abrir(&format!("https://www.youtube.com/results?search_query={}", crate::hub::url(&format!("{a} {t} clipe oficial"))), ""); }
        if (u.botao(r(x + w - 124.0, y + 60.0, 110.0, 34.0), "Baixar e usar", 1, livre && !l.trim().is_empty()) || e == Some(true)) && livre {
            match (crate::yt::codigo(&l), crate::midia::pasta_clipes()) {
                (Some(c), Some(d)) => {
                    let (t, a) = (t.to_string(), a.to_string());
                    self.ocupado = Some("Preparando...".into());
                    self.cor.fundo(move |k| { let n = if a.is_empty() { t.clone() } else { format!("{a} - {t}") }; let r = crate::yt::baixar(&c, &d, &n, &|s| k.manda(Msg::Baixando(s))); k.manda(Msg::Mus(MMsg::Pronto(t, a, r))); });
                }
                _ => self.dizer("Esse link não é de um vídeo do YouTube".into(), false),
            }
        }
        self.mus.link = l;
        y += 126.0;
        self.cartao(u, x, y, w, 56.0);
        self.linha(u, r(x, y, w, 56.0), 0, None, "Um arquivo do PC", "MP4, MKV, WebM ou MOV. Ele continua onde está", 160.0);
        if u.botao(r(x + w - 144.0, y + 13.0, 130.0, 30.0), "Escolher arquivo", 0, livre) { if let Some(p) = escolher(false) { let p = std::path::PathBuf::from(p); if p.extension().is_some_and(|e| ["mp4", "mkv", "webm", "mov", "m4v", "avi", "wmv"].contains(&e.to_string_lossy().to_lowercase().as_str())) { self.mus_por(t, a, &p); return y + 200.0; } self.dizer("Escolha um vídeo".into(), false); } }
        y += 74.0;
        y = self.rotulo(u, x, y, "Já baixados neste PC");
        if self.mus.pc.is_none() { self.mus.pc = Some(vec![]); self.cor.fundo(|c| { let l = crate::yt::no_pc(); c.manda(Msg::Mus(MMsg::NoPc(l.clone()))); crate::yt::minis(&l, || c.manda(Msg::Mus(MMsg::Mini))); }); }
        let l = self.mus.pc.clone().unwrap_or_default();
        if l.is_empty() { self.cartao(u, x, y, w, 64.0); u.txt(r(x + 16.0, y, w - 32.0, 64.0), "Nenhum vídeo nas pastas Vídeos, Downloads e clipes", 13.0, 500, Cor(BR, 0.55), Al::C); return y + 64.0; }
        u.carga = 4;
        let re = std::mem::take(&mut self.refoto);
        let q = (w - 36.0) / 4.0;
        let h = q * 9.0 / 16.0;
        for (k, v) in l.iter().enumerate() {
            let c = r(x + (k % 4) as f32 * (q + 12.0), y + (k / 4) as f32 * (h + 36.0), q, h);
            if c.y > 1600.0 || c.y + h + 36.0 < 0.0 { continue; }
            let (s, cl) = u.area(c);
            let m = txt(v, "mini");
            if re { u.esquecer_vazia(&m); }
            let b = u.mola(id(&m), s as u8 as f32, 420.0, 30.0);
            let c2 = c.dentro(-2.0 * b);
            if std::fs::metadata(&m).map_or(0, |m| m.len()) == 0 || !u.foto(&m, c2, 10.0) { u.ret(c2, 10.0, Cor(CARTAO, 1.0)); u.ico(c.x + q / 2.0, c.y + h / 2.0, 22.0, ic::FILME, Cor(BR, 0.25)); }
            u.txt(r(c.x + 2.0, c.y + h + 5.0, q - 4.0, 18.0), &txt(v, "nome"), 11.5, 500, Cor(BR, 0.75), Al::E);
            if cl && livre { self.mus_por(t, a, std::path::Path::new(&txt(v, "arq"))); break; }
        }
        y + l.len().div_ceil(4) as f32 * (h + 36.0)
    }
}
