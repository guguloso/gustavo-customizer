//! Paginas "Visuais" (scripts da pessoa e da comunidade) e "Loja".
use super::*;
use crate::{loja, visual::{self, Ficha}};

const CASA: &str = "https://github.com/guguloso/gustavo-customizer";
#[derive(Clone)] pub struct Vl { arq: String, f: Ficha }
#[derive(Clone)] pub struct Dela { nome: String, autor: String, num: u64, gostam: u64, s: String, f: Ficha }
pub enum VMsg { Dela(Result<Vec<Dela>, String>), Loja(Vec<loja::App>), Logo, Pronto(Result<String, String>) }
#[derive(Default)] pub struct Vis { l: Vec<Vl>, marca: u64, dela: Option<Result<Vec<Dela>, String>>, lendo: bool, loja: Vec<loja::App>, est: Vec<loja::Estado>, cat: String, abriu: bool }

pub fn limpo(s: &str) -> String { limpo_ate(s, 40) }
pub fn limpo_ate(s: &str, n: usize) -> String { s.chars().filter(|c| !"\\/:*?\"<>|".contains(*c) && !c.is_control()).collect::<String>().trim().trim_matches('.').chars().take(n).collect() }
/// Os visuais publicados sao "issues" abertas do repositorio, com o script dentro. Fechar a issue tira daqui.
fn buscar_deles() -> Result<Vec<Dela>, String> {
    let g = ajustes::dados().join("comunidade.json");
    let fresco = std::fs::metadata(&g).and_then(|m| m.modified()).ok().and_then(|m| m.elapsed().ok()).is_some_and(|d| d.as_secs() < 300);
    let b = if fresco { std::fs::read(&g).map_err(|e| e.to_string())? } else {
        match papel::pedir("GET", "https://api.github.com/repos/guguloso/gustavo-customizer/issues?state=open&per_page=100", "Accept: application/vnd.github+json\r\n", &[], 16 << 20, &|_, _| ()) {
            Ok(r) => { let _ = std::fs::write(&g, &r.corpo); r.corpo }
            Err(e) => std::fs::read(&g).map_err(|_| e)?,
        }
    };
    let j: Value = serde_json::from_slice(&b).map_err(|_| "o GitHub respondeu algo estranho".to_string())?;
    let mut l: Vec<Dela> = j.as_array().into_iter().flatten().filter_map(|i| {
        let t = i["title"].as_str()?;
        if !t.to_lowercase().starts_with("[visual]") || i["pull_request"].is_object() { return None; }
        let c = i["body"].as_str()?.replace("\r\n", "\n");
        let a = c.find("```")?;
        let c = &c[a + 3..];
        let s = c[c.find('\n')? + 1..].split("\n```").next()?.to_string();
        let f = visual::conferir(&s);
        if !f.erro.is_empty() { return None; } // com erro nem aparece
        let nome = limpo(&t[8..]);
        (!nome.is_empty()).then(|| Dela { nome, autor: i["user"]["login"].as_str().unwrap_or("").chars().take(40).collect(), num: i["number"].as_u64().unwrap_or(0), gostam: i["reactions"]["+1"].as_u64().unwrap_or(0) + i["reactions"]["heart"].as_u64().unwrap_or(0), s, f })
    }).collect();
    l.sort_by_key(|d| std::cmp::Reverse((d.gostam, d.num)));
    Ok(l)
}

impl App {
    pub fn vis_entrar(&mut self) { self.vis_ler(true); }
    pub fn vis_ler(&mut self, ja: bool) {
        let p = visual::pasta();
        let mut a: Vec<(String, std::time::SystemTime)> = std::fs::read_dir(&p).into_iter().flatten().flatten().map(|e| (e.path(), e.metadata().and_then(|m| m.modified()).unwrap_or(std::time::UNIX_EPOCH))).filter(|x| x.0.extension().is_some_and(|x| x == visual::EXT)).filter_map(|x| Some((x.0.file_stem()?.to_string_lossy().into_owned(), x.1))).collect();
        a.sort_by_key(|x| x.0.to_lowercase());
        let m = a.iter().fold(3u64, |h, x| h.wrapping_mul(31).wrapping_add(id(&format!("{}{:?}", x.0, x.1))));
        if m == self.vis.marca && !ja { return; }
        self.vis.marca = m;
        self.vis.l = a.into_iter().take(200).map(|(n, _)| { let f = std::fs::read_to_string(p.join(format!("{n}.{}", visual::EXT))).map(|s| visual::conferir(&s)).unwrap_or_default(); Vl { arq: n, f } }).collect();
        self.outra = true;
    }
    pub fn vis_chegou(&mut self, m: VMsg) {
        match m {
            VMsg::Dela(r) => { self.vis.lendo = false; self.vis.dela = Some(r); }
            VMsg::Loja(l) => { self.vis.est = l.iter().map(loja::estado).collect(); self.vis.loja = l; self.refoto = true; }
            VMsg::Logo => self.refoto = true,
            VMsg::Pronto(r) => { self.ocupado = None; self.vis.est = self.vis.loja.iter().map(loja::estado).collect(); match r { Ok(s) => self.dizer(s, true), Err(e) => self.dizer(format!("Não deu: {e}"), false) } }
        }
    }
    fn vis_usar(&mut self, n: &str) { self.cfgp(&[("visual", json!(n))]); if self.ligada { self.dizer(if n.is_empty() { "Visual desligado. Voltou tudo ao que era".into() } else { format!("{n} em uso") }, true); } }
    pub fn vis_apagar(&mut self, n: &str) { if self.cfg.s("visual", "") == n { self.cfgp(&[("visual", json!(""))]); } let ok = crate::acoes::para_lixeira(&visual::pasta().join(format!("{n}.{}", visual::EXT))); self.dizer(if ok { "Foi para a Lixeira".into() } else { "Não apagou".into() }, ok); self.vis_ler(true); }
    fn vis_editar(n: &str) { crate::acoes::abrir("notepad.exe", &format!("\"{}\"", visual::pasta().join(format!("{n}.{}", visual::EXT)).display())); }
    pub fn vis_guardar(&mut self, nome: &str, s: &str) -> Option<String> { let p = visual::pasta(); let n = limpo(nome); if n.is_empty() { return None; } let n = (1..).map(|k| if k == 1 { n.clone() } else { format!("{n} {k}") }).find(|n| !p.join(format!("{n}.{}", visual::EXT)).exists())?; match std::fs::write(p.join(format!("{n}.{}", visual::EXT)), s) { Ok(()) => { self.vis_ler(true); Some(n) } Err(e) => { self.dizer(format!("Não salvou: {e}"), false); None } } }
    /// Abre a pagina de publicar ja preenchida. O envio e a pessoa quem faz, com a conta dela.
    fn vis_publicar(&mut self, v: &Vl) {
        let Ok(s) = std::fs::read_to_string(visual::pasta().join(format!("{}.{}", v.arq, visual::EXT))) else { return };
        let nome = if v.f.nome.is_empty() { &v.arq } else { &v.f.nome };
        let base = format!("{CASA}/issues/new?template=visual.yml&title={}", crate::hub::url(&format!("[Visual] {nome}")));
        let cheio = format!("{base}&codigo={}", crate::hub::url(&s));
        if cheio.len() < 7000 { crate::acoes::abrir(&cheio, ""); self.dizer("Confira no GitHub e clique em Create para publicar".into(), true); }
        else { captura::copiar_texto(crate::hwnd(), &s); crate::acoes::abrir(&base, ""); self.dizer("O script foi copiado. Cole no campo Código e publique".into(), true); }
    }
    /// Miniatura da tela com as opcoes que o visual muda, por cima das de agora.
    fn vis_mini(&self, u: &mut Ui, q: R, f: &Ficha, raio: f32) {
        let c = barra::Cfg { v: self.cfg.v.clone(), em: f.op.clone() };
        let fx = std::mem::replace(&mut u.fixo, true);
        let ac = cor_de(&c.s("acento", "Azul"));
        let cl = c.s("modo", "escuro") == "claro";
        let hx = |k: &str| visual::hex(&c.s(k, ""));
        u.degrade(q, raio, Cor(mistura(ac, if cl { 0xffffff } else { 0x05060c }, if cl { 0.55 } else { 0.62 }), 1.0), Cor(mistura(ac, 0x05060c, if cl { 0.25 } else { 0.86 }), 1.0), false);
        let vid = if cl { 0xf6f6f8 } else { 0x1c1c1f };
        let tin = if cl { 0x141418 } else { 0xfffffe };
        if c.b("mostra_barra", true) {
            u.ret(r(q.x + 6.0, q.y + 6.0, q.w - 12.0, 13.0), 5.0, Cor(hx("barra_cor").unwrap_or(vid), 0.72));
            u.ret(r(q.x + 13.0, q.y + 10.5, 26.0, 4.0), 2.0, Cor(tin, 0.75));
            let n = ["ver_som", "ver_busca", "ver_central", "ver_rede_botao"].iter().filter(|k| c.b(k, true)).count();
            for k in 0..n { u.bola(q.x + q.w - 15.0 - 8.0 * k as f32, q.y + 12.5, 1.9, Cor(tin, 0.8)); }
            if f.texto { u.ret(r(q.x + q.w - 60.0 - 8.0 * n as f32, q.y + 10.5, 42.0, 4.0), 2.0, Cor(tin, 0.55)); }
        }
        if c.b("mostra_ilha", true) { u.ret(r(q.x + q.w / 2.0 - 25.0, q.y + 7.5, 50.0, 10.0), 5.0, Cor(if c.s("ilha_cor", "musica") == "preta" { 1 } else { mistura(ac, 1, 0.5) }, 1.0)); }
        if c.b("mostra_dock", true) {
            let (t, v) = (9.0 + c.n("dock_tam", 44) as f32 * 0.2, 2.0 + c.n("dock_vao", 6) as f32 * 0.35);
            let n = 6.0;
            let (l, a) = (n * (t + v) - v + 12.0, t + 10.0);
            let d = r(q.x + (q.w - l) / 2.0, q.y + q.h - a - 5.0 - c.n("dock_baixo", 7) as f32 * 0.25, l, a);
            let z = a * c.n("dock_canto", 68) as f32 / 200.0;
            u.ret(d, z, Cor(hx("dock_cor").unwrap_or(vid), (c.f("dock_opac", 0.75) as f32).max(0.2)));
            u.borda(d, z, Cor(hx("dock_borda").unwrap_or(0xffffff), if hx("dock_borda").is_some() { 0.95 } else { 0.2 }), 1.0);
            let est = c.s("tema_icones", "iOS");
            const P: [u32; 6] = [0x8e8e93, 0x1f9bff, 0xff7a45, 0x30d158, 0x7683ff, 0xff4f8b];
            for (k, p) in P.iter().enumerate() {
                let cc = match est.as_str() { "iOS" => *p, "Preto e branco" | "Escuro" | "Mangá" => 0x3a3a40, "Vidro" => 0xc9d2e2, "Rosa" => 0xff9ebf, "Azul" => 0x7db8ff, "Lilás" => 0xb9a3ff, "Menta" => 0x86ddbb, "Pêssego" => 0xffb38a, "Pink" => 0xff1d65, "Fogo" => 0x5a2410, _ => ac };
                let dy = if f.anima { (k as f32 * 1.1).sin() * 1.6 } else { 0.0 };
                u.ret(r(d.x + 6.0 + k as f32 * (t + v), d.y + 4.0 + dy, t, t), t * 0.27, Cor(cc, 1.0));
            }
        }
        u.borda(q, raio, Cor(0xffffff, 0.1), 1.0);
        u.fixo = fx;
    }

    pub fn p_visuais(&mut self, u: &mut Ui, x: f32, y: f32, w: f32) -> f32 {
        let mut y = self.titulo(u, x, y, w, "Visuais", ["Um visual é um script que muda o dock, a barra e a ilha. Suas opções continuam guardadas: desligou, volta tudo.", "Visuais feitos por outras pessoas. Rodam isolados: não mexem em arquivos nem na internet."][self.aba.min(1)]);
        let antes = self.aba;
        y = self.abas(u, x, y, &["Meus visuais", "Comunidade"]);
        if self.aba == 1 { if antes != 1 { self.vis.dela = self.vis.dela.take().filter(|r| r.is_ok()); } return self.vis_deles(u, x, y, w); }
        let uso = self.cfg.s("visual", "");
        if u.botao(r(x, y, 120.0, 34.0), "Novo script", 1, true) { if let Some(n) = self.vis_guardar("Meu visual", MODELO) { Self::vis_editar(&n); self.dizer("Mude e salve no Bloco de Notas. Aparece na hora".into(), true); } }
        if u.botao(r(x + 128.0, y, 190.0, 34.0), "Guardar o visual de agora", 0, true) {
            let mut v = barra::Cfg::ler();
            if let Some(a) = self.vis.l.iter().find(|v| v.arq == uso) { for (k, x) in &a.f.op { v.v.insert(k.clone(), x.clone()); } }
            let s = visual::do_atual(&v, "Meu visual", "");
            if self.vis_guardar("Meu visual", &s).is_some() { self.dizer("Guardado. Clique em Editar para dar um nome".into(), true); }
        }
        if u.botao(r(x + 326.0, y, 100.0, 34.0), "Abrir pasta", 0, true) { crate::acoes::abrir(&visual::pasta().to_string_lossy(), ""); }
        if u.botao(r(x + 434.0, y, 110.0, 34.0), "Como fazer", 0, true) { crate::acoes::abrir(&format!("{CASA}/blob/main/VISUAIS.md"), ""); }
        if !uso.is_empty() && u.botao(r(x + w - 96.0, y, 96.0, 34.0), "Desligar", 0, true) { self.vis_usar(""); }
        y += 52.0;
        let l = self.vis.l.clone();
        if l.is_empty() {
            self.cartao(u, x, y, w, 84.0);
            u.txt(r(x + 16.0, y, w - 200.0, 84.0), "Nenhum visual aqui", 13.0, 500, Cor(BR, 0.55), Al::E);
            if u.botao(r(x + w - 174.0, y + 25.0, 160.0, 34.0), "Trazer os exemplos", 0, true) { visual::trazer_prontos(); self.vis_ler(true); }
            return y + 84.0;
        }
        let cw = (w - 28.0) / 3.0;
        let ch = cw * 0.56;
        for (k, v) in l.iter().enumerate() {
            let q = r(x + (k % 3) as f32 * (cw + 14.0), y + (k / 3) as f32 * (ch + 104.0), cw, ch + 90.0);
            if q.y > 1700.0 || q.y < -q.h { continue; }
            let sel = uso == v.arq;
            self.cartao(u, q.x, q.y, q.w, q.h);
            if sel { u.borda(q.dentro(-1.0), 14.0, Cor(acento(), 1.0), 2.0); }
            let m = r(q.x + 6.0, q.y + 6.0, q.w - 12.0, ch - 6.0);
            self.vis_mini(u, m, &v.f, 9.0);
            let (_, c) = u.area(m);
            let erro = if !v.f.erro.is_empty() { Some(v.f.erro.clone()) } else if sel { visual::erro(&v.arq) } else { None };
            u.txt(r(q.x + 12.0, q.y + ch + 5.0, q.w - 24.0, 18.0), if v.f.nome.is_empty() || l.iter().any(|x| x.arq != v.arq && x.f.nome == v.f.nome) { &v.arq } else { &v.f.nome }, 13.0, 600, Cor(BR, 0.95), Al::E);
            let d = match &erro { Some(e) => format!("Erro na {e}").replace("Erro na linha", "Erro: linha"), None => if v.f.sobre.is_empty() { if v.f.anima { "Com movimento".into() } else { "Sem descrição".into() } } else { v.f.sobre.clone() } };
            u.txt(r(q.x + 12.0, q.y + ch + 23.0, q.w - 24.0, 16.0), &d, 11.0, 400, if erro.is_some() { Cor(AMARELO, 1.0) } else { Cor(BR, 0.5) }, Al::E);
            let yb = q.y + ch + 48.0;
            let usar = u.botao(r(q.x + 10.0, yb, 74.0, 30.0), if sel { "Em uso" } else { "Usar" }, if sel { 0 } else { 1 }, v.f.erro.is_empty());
            if usar || c && v.f.erro.is_empty() { let n = if sel { "" } else { v.arq.as_str() }; self.vis_usar(n); }
            if u.botao(r(q.x + 90.0, yb, 62.0, 30.0), "Editar", 0, true) { Self::vis_editar(&v.arq); }
            for (i, (ic_, t)) in [(ic::COMPARTILHAR, 1), (ic::TRASH, 2)].into_iter().enumerate() {
                let b = r(q.x + q.w - 76.0 + 34.0 * i as f32, yb, 30.0, 30.0);
                let (s, c) = u.area(b);
                u.ret(b, 8.0, Cor(BR, if s { 0.15 } else { 0.07 }));
                u.ico(b.x + 15.0, b.y + 15.0, 14.0, ic_, Cor(BR, 0.8));
                if c && t == 1 { if v.f.erro.is_empty() { self.vis_publicar(v); } else { self.dizer("Conserte o erro antes de compartilhar".into(), false); } }
                if c && t == 2 { self.modal = Some(Modal { titulo: "Apagar este visual?".into(), texto: "O script vai para a Lixeira do Windows.".into(), itens: vec![v.arq.clone()], botao: "Apagar".into(), perigo: true, acao: Acao::ApagarVisual(v.arq.clone()) }); }
            }
        }
        y + l.len().div_ceil(3) as f32 * (ch + 104.0)
    }
    fn vis_deles(&mut self, u: &mut Ui, x: f32, mut y: f32, w: f32) -> f32 {
        if self.vis.dela.is_none() && !self.vis.lendo { self.vis.lendo = true; self.cor.fundo(|c| c.manda(Msg::Vis(VMsg::Dela(buscar_deles())))); }
        if u.botao(r(x, y, 160.0, 34.0), "Compartilhar o meu", 1, true) { self.aba = 0; self.dizer("Clique no botão de compartilhar do visual que quiser publicar".into(), true); }
        if u.botao(r(x + 168.0, y, 96.0, 34.0), "Atualizar", 0, !self.vis.lendo) { let _ = std::fs::remove_file(ajustes::dados().join("comunidade.json")); self.vis.dela = None; }
        y += 52.0;
        let l = match &self.vis.dela {
            None => { u.txt(r(x, y, w, 80.0), "Procurando...", 13.0, 500, Cor(BR, 0.5), Al::C); return y + 80.0; }
            Some(Err(e)) => { self.cartao(u, x, y, w, 76.0); u.txt(r(x + 16.0, y, w - 32.0, 76.0), &format!("Não deu para buscar: {e}"), 13.0, 500, Cor(BR, 0.6), Al::C); return y + 76.0; }
            Some(Ok(l)) => l.clone(),
        };
        if l.is_empty() {
            u.ico(x + w / 2.0, y + 50.0, 36.0, ic::PESSOAS, Cor(BR, 0.22));
            u.txt(r(x, y + 80.0, w, 24.0), "Ninguém publicou ainda", 14.0, 600, Cor(BR, 0.7), Al::C);
            u.txt(r(x, y + 104.0, w, 20.0), "O primeiro pode ser o seu", 12.5, 400, Cor(BR, 0.5), Al::C);
            return y + 150.0;
        }
        let cw = (w - 28.0) / 3.0;
        let ch = cw * 0.56;
        for (k, v) in l.iter().enumerate() {
            let q = r(x + (k % 3) as f32 * (cw + 14.0), y + (k / 3) as f32 * (ch + 104.0), cw, ch + 90.0);
            if q.y > 1700.0 || q.y < -q.h { continue; }
            self.cartao(u, q.x, q.y, q.w, q.h);
            self.vis_mini(u, r(q.x + 6.0, q.y + 6.0, q.w - 12.0, ch - 6.0), &v.f, 9.0);
            u.txt(r(q.x + 12.0, q.y + ch + 5.0, q.w - 70.0, 18.0), &v.nome, 13.0, 600, Cor(BR, 0.95), Al::E);
            u.ico(q.x + q.w - 40.0, q.y + ch + 14.0, 12.0, ic::CORACAO_C, Cor(0xff4f6d, 0.9));
            u.txt(r(q.x + q.w - 32.0, q.y + ch + 5.0, 24.0, 18.0), &v.gostam.to_string(), 11.5, 600, Cor(BR, 0.7), Al::E);
            let d = if v.f.sobre.is_empty() { format!("por {}", v.autor) } else { format!("por {} · {}", v.autor, v.f.sobre) };
            u.txt(r(q.x + 12.0, q.y + ch + 23.0, q.w - 24.0, 16.0), &d, 11.0, 400, Cor(BR, 0.5), Al::E);
            let yb = q.y + ch + 48.0;
            if u.botao(r(q.x + 10.0, yb, 104.0, 30.0), "Pegar e usar", 1, true) { if let Some(n) = self.vis_guardar(&v.nome, &v.s) { self.vis_usar(&n); } }
            if u.botao(r(q.x + 120.0, yb, 84.0, 30.0), "Ver script", 0, true) { crate::acoes::abrir(&format!("{CASA}/issues/{}", v.num), ""); }
        }
        y + l.len().div_ceil(3) as f32 * (ch + 104.0)
    }

    // loja -------------------------------------------------------------------------
    pub fn loja_entrar(&mut self) {
        self.vis.loja = loja::lista();
        self.vis.est = self.vis.loja.iter().map(loja::estado).collect();
        if !self.vis.abriu { self.vis.abriu = true; let l = self.vis.loja.clone(); self.cor.fundo(move |c| { let l = match loja::nova() { Some(n) => { if n != l { c.manda(Msg::Vis(VMsg::Loja(n.clone()))); } n } None => l }; loja::logos(&l, || c.manda(Msg::Vis(VMsg::Logo))); }); }
    }
    pub fn loja_instalar(&mut self, k: usize) {
        let Some(a) = self.vis.loja.get(k).cloned() else { return };
        self.ocupado = Some(format!("Procurando o {}...", a.nome));
        self.cor.fundo(move |c| {
            unsafe { let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED); }
            let ult = std::cell::Cell::new(0);
            let r = loja::instalar(&a, &|n, t| if n / 1_000_000 != ult.get() { ult.set(n / 1_000_000); c.manda(Msg::Baixando(if t > 0 { format!("Baixando {}: {}%", a.nome, n * 100 / t) } else { format!("Baixando {}", a.nome) })); });
            c.manda(Msg::Vis(VMsg::Pronto(r)));
        });
    }
    pub fn p_loja(&mut self, u: &mut Ui, x: f32, y: f32, w: f32) -> f32 {
        let mut y = self.titulo(u, x, y, w, "Loja Rust", "Só programas feitos em Rust: leves e de código aberto. Vêm da página oficial de cada um, e o arquivo é conferido antes de abrir.");
        let l = self.vis.loja.clone();
        let mut cats: Vec<String> = vec![]; for a in &l { if !cats.contains(&a.cat) { cats.push(a.cat.clone()); } }
        let mut bx = x;
        for c in std::iter::once(String::new()).chain(cats) {
            let n = if c.is_empty() { "Todos" } else { &c };
            let lg = u.larg(n, 12.0, 500) + 24.0;
            if bx + lg > x + w { bx = x; y += 36.0; }
            let q = r(bx, y, lg, 28.0);
            let (s, k) = u.area(q);
            let sel = self.vis.cat == c;
            u.ret(q, 14.0, if sel { Cor(acento(), 0.9) } else { Cor(BR, if s { 0.13 } else { 0.07 }) });
            u.txt(q, n, 12.0, 500, Cor(if sel { 0xfffffe } else { BR }, if sel { 1.0 } else { 0.8 }), Al::C);
            if k { self.vis.cat = c.clone(); }
            bx += lg + 8.0;
        }
        y += 44.0;
        u.carga = 6;
        let re = std::mem::take(&mut self.refoto);
        let cw = (w - 14.0) / 2.0;
        let livre = self.ocupado.is_none();
        let ver: Vec<(usize, loja::App)> = l.into_iter().enumerate().filter(|a| self.vis.cat.is_empty() || a.1.cat == self.vis.cat).collect();
        let n = ver.len();
        for (k, (i, a)) in ver.into_iter().enumerate() {
            let q = r(x + (k % 2) as f32 * (cw + 14.0), y + (k / 2) as f32 * 132.0, cw, 118.0);
            if q.y > 1700.0 || q.y < -130.0 { continue; }
            self.cartao(u, q.x, q.y, q.w, q.h);
            let g = loja::logo(&a).to_string_lossy().into_owned();
            if re { u.esquecer_vazia(&g); }
            let f = r(q.x + 14.0, q.y + 14.0, 46.0, 46.0);
            u.ret(f, 11.0, Cor(BR, 0.08));
            if !std::path::Path::new(&g).exists() || !u.foto(&g, f, 11.0) { u.ico(f.x + 23.0, f.y + 23.0, 22.0, ic::CUBO, Cor(BR, 0.5)); }
            let e = self.vis.est.get(i).cloned().unwrap_or_default();
            u.txt(r(q.x + 72.0, q.y + 13.0, q.w - 190.0, 20.0), &a.nome, 14.0, 600, Cor(BR, 0.96), Al::E);
            u.txt(r(q.x + 72.0, q.y + 33.0, q.w - 190.0, 16.0), &if e.versao.is_empty() { a.cat.clone() } else { format!("{} · {}", a.cat, e.versao) }, 11.0, 500, Cor(acento(), 0.95), Al::E);
            u.par(q.x + 14.0, q.y + 69.0, q.w - 28.0, &if a.nota.is_empty() { a.sobre.clone() } else { format!("{}. {}", a.sobre, a.nota) }, 12.0, 400, Cor(BR, 0.6));
            let tem = e.abre.is_some();
            if u.botao(r(q.x + q.w - 98.0, q.y + 16.0, 84.0, 32.0), if tem { "Abrir" } else { "Instalar" }, if tem { 0 } else { 1 }, tem || livre) {
                if tem { loja::abrir(&a, &e); } else {
                    self.modal = Some(Modal { titulo: format!("Instalar o {}?", a.nome), texto: format!("Vai baixar a última versão de github.com/{} e {}.", a.repo, match a.tipo.as_str() { "instalador" => "abrir o instalador dele", _ => "guardar na pasta da loja, com atalho no menu Iniciar" }), itens: if a.nota.is_empty() { vec![] } else { vec![a.nota.clone()] }, botao: "Instalar".into(), perigo: false, acao: Acao::InstalarApp(i) });
                }
            }
            let mut dx = q.x + q.w - 98.0;
            for (on, ic_, t) in [(true, ic::ABRIR_FORA, 0), (tem, ic::BAIXAR, 1), (tem, ic::TRASH, 2)] {
                if !on { continue; }
                dx -= 36.0;
                let b = r(dx, q.y + 17.0, 30.0, 30.0);
                let (s, c) = u.area(b);
                u.ret(b, 8.0, Cor(BR, if s { 0.15 } else { 0.0 }));
                u.ico(b.x + 15.0, b.y + 15.0, 15.0, ic_, Cor(BR, if s { 0.9 } else { 0.5 }));
                if c { match t { 0 => { crate::acoes::abrir(&format!("https://github.com/{}", a.repo), ""); } 1 => if livre { self.loja_instalar(i); }, _ => { match loja::tirar(&a) { Ok(()) => { self.vis.est = self.vis.loja.iter().map(loja::estado).collect(); } Err(e) => self.dizer(e, false) } } } }
            }
        }
        y += n.div_ceil(2) as f32 * 132.0 + 4.0;
        self.cartao(u, x, y, w, 58.0);
        self.linha(u, r(x, y, w, 58.0), 0, Some((ic::ENVIAR, 0xff9f0a)), "Fez ou conhece um app em Rust?", "Sugira no GitHub e ele pode entrar na loja", 130.0);
        if u.botao(r(x + w - 114.0, y + 14.0, 100.0, 30.0), "Sugerir", 0, true) { crate::acoes::abrir(&format!("{CASA}/issues/new?template=app.yml"), ""); }
        y + 58.0
    }
}
const MODELO: &str = "// nome: Meu visual
// autor: \n// sobre: \n
// Mude os valores e salve: aparece na hora.
dock.tamanho = 48;     // 30 a 72
dock.zoom = 60;        // 0 a 100
dock.cantos = 80;      // 0 (reto) a 100 (redondo)
dock.espaco = 8;

// Cores: tire as barras para usar
// tema.acento = '#ff4f8b';
// dock.cor = '#1a1030';
// dock.borda = '#ff4f8b';

// Movimento de cada ícone. t = segundos, i.n = posição, i.mouse = 0 a 1
// dock.icone = (i) => ({ y: sin(t * 3 + i.n * 0.5) * 3 });

// Texto na barra de cima
// barra.texto = () => musica.tocando ? musica.titulo : 'CPU ' + pc.cpu + '%';
";
