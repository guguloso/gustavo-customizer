//! Paginas "Estilo" (cor e forma de tudo), "Programas", "Animacoes", "Letras" e "Plugins".
use super::*;
use crate::{anima::{self, Anim}, letras, plugins::{self, Ficha}, topo};

const CASA: &str = "https://github.com/guguloso/gustavo-customizer";
#[derive(Clone)] struct Pl { arq: String, f: Ficha, on: bool }
#[derive(Clone)] pub struct Dele { nome: String, autor: String, num: u64, gostam: u64, s: String, f: Ficha }
#[derive(Default)] pub struct Est { l: Vec<Pl>, marca: u64, erros: Value, abre: Option<String>, deles: Option<Result<Vec<Dele>, String>>, lendo: bool, cfg: Value, letra: Value, meus: Vec<String>, an: Option<Anim>, an_velha: String, puxa: Option<u8>, fontes: Vec<String>, vez: usize, tempo: f32 }
pub enum EMsg { Deles(Result<Vec<Dele>, String>) }
type Cores<'a> = &'a [(&'static str, &'a str, &'a str)];

fn buscar_deles() -> Result<Vec<Dele>, String> {
    let r = papel::pedir("GET", "https://api.github.com/repos/guguloso/gustavo-customizer/issues?state=open&per_page=100", "Accept: application/vnd.github+json\r\n", &[], 16 << 20, &|_, _| ())?;
    let j: Value = serde_json::from_slice(&r.corpo).map_err(|_| "o GitHub respondeu algo estranho".to_string())?;
    let mut l: Vec<Dele> = j.as_array().into_iter().flatten().filter_map(|i| {
        let t = i["title"].as_str()?;
        if !t.to_lowercase().starts_with("[plugin]") || i["pull_request"].is_object() { return None; }
        let c = i["body"].as_str()?.replace("\r\n", "\n");
        let c = &c[c.find("```")? + 3..];
        let s = c[c.find('\n')? + 1..].split("\n```").next()?.to_string();
        let f = plugins::conferir(&s);
        let nome = visuais_pg::limpo(&t[8..]);
        (f.erro.is_empty() && !nome.is_empty()).then(|| Dele { nome, autor: i["user"]["login"].as_str().unwrap_or("").chars().take(40).collect(), num: i["number"].as_u64().unwrap_or(0), gostam: i["reactions"]["+1"].as_u64().unwrap_or(0) + i["reactions"]["heart"].as_u64().unwrap_or(0), s, f })
    }).collect();
    l.sort_by_key(|d| std::cmp::Reverse((d.gostam, d.num)));
    Ok(l)
}
/// Miniatura de uma janela passando pela animacao. `t` de 0 a 1.
fn mostrar(u: &mut Ui, q: R, a: &Anim, t: f32, volta: bool, raio: f32) {
    let fx = std::mem::replace(&mut u.fixo, true);
    u.degrade(q, raio, Cor(mistura(acento(), 0x05060c, 0.62), 1.0), Cor(mistura(acento(), 0x05060c, 0.86), 1.0), false);
    u.recortar(q.dentro(1.0));
    let (dw, dh) = (q.w * 0.42, q.h * 0.09);
    let d = r(q.x + (q.w - dw) / 2.0, q.y + q.h - dh - 5.0, dw, dh);
    u.ret(d, dh * 0.4, Cor(0xffffff, 0.16));
    let l = dh - 4.0;
    for k in 0..5 { u.ret(r(d.x + d.w / 2.0 - l / 2.0 + (k as f32 - 2.0) * (l + 5.0), d.y + 2.0, l, l), l * 0.28, Cor(if k == 2 { acento() } else { 0xffffff }, if k == 2 { 1.0 } else { 0.4 })); }
    let j = (q.x + q.w * 0.22, q.y + q.h * 0.14, q.w * 0.56, q.h * 0.56);
    let c = anima::cena(a, t, volta, j, (d.x + d.w / 2.0 - l / 2.0, d.y + 2.0, l, l));
    if t <= 0.0 && !volta { // parada: poucos retangulos bastam
        u.ret(r(j.0, j.1, j.2, j.3), 0.0, Cor(0xf7f8fb, 1.0)); u.ret(r(j.0, j.1, j.2, j.3 * 0.12), 0.0, Cor(0xd5d8e2, 1.0));
        for (y, w, h, c) in [(0.24, 0.44, 0.1, acento()), (0.42, 0.8, 0.055, 0xc4c8d2), (0.56, 0.8, 0.055, 0xc4c8d2), (0.7, 0.5, 0.055, 0xc4c8d2)] { u.ret(r(j.0 + j.2 * 0.08, j.1 + j.3 * y, j.2 * w, j.3 * h), 0.0, Cor(c, 1.0)); }
        u.soltar(); u.borda(q, raio, Cor(0xffffff, 0.1), 1.0); u.fixo = fx;
        return;
    }
    let n = 34;
    for k in 0..n {
        let y = c.y + c.h * k as f32 / n as f32;
        let (v, x, w) = c.linha(y + c.h / n as f32 / 2.0);
        let h = c.h / n as f32 + 0.35;
        u.ret(r(x, y, w, h), 0.0, Cor(if v < 0.13 { 0xd5d8e2 } else { 0xf7f8fb }, c.op));
        if (0.24..0.34).contains(&v) { u.ret(r(x + w * 0.08, y, w * 0.44, h), 0.0, Cor(acento(), c.op)); }
        if (0.42..0.48).contains(&v) || (0.56..0.62).contains(&v) || (0.7..0.76).contains(&v) { u.ret(r(x + w * 0.08, y, w * if v > 0.68 { 0.5 } else { 0.8 }, h), 0.0, Cor(0xc4c8d2, c.op)); }
    }
    u.soltar();
    u.borda(q, raio, Cor(0xffffff, 0.1), 1.0);
    u.fixo = fx;
}

impl App {
    pub fn est_entrar(&mut self) {
        self.cfg = barra::Cfg::ler();
        match self.pg { Pg::Plugins => { let p = ajustes::dados().join("plugin_abrir"); self.est.abre = std::fs::read_to_string(&p).ok(); let _ = std::fs::remove_file(p); self.pl_ler(true); } Pg::Letras => self.lt_ler(), _ => {} }
    }
    pub fn est_tique(&mut self) -> bool { match self.pg { Pg::Plugins => { if self.volta % 2 == 0 { self.pl_ler(false); } true } Pg::Letras => { self.lt_ler(); true } _ => false } }
    pub fn est_chegou(&mut self, m: EMsg) { match m { EMsg::Deles(r) => { self.est.lendo = false; self.est.deles = Some(r); } } }

    // pecas -----------------------------------------------------------------------
    fn cores(&mut self, u: &mut Ui, x: f32, y: f32, w: f32, l: Cores) -> f32 {
        self.cartao(u, x, y, w, 54.0 * l.len() as f32);
        for (k, (c, n, d)) in l.iter().enumerate() {
            let q = r(x, y + 54.0 * k as f32, w, 54.0);
            self.linha(u, q, k, None, n, d, 260.0);
            let v = self.cfg.s(c, "");
            let at = crate::visual::hex(&v);
            let b = r(x + w - 112.0, q.y + 12.0, 98.0, 30.0);
            if let Some(a) = at { u.bola(b.x - 26.0, q.y + 27.0, 10.0, Cor(a, 1.0)); u.borda(r(b.x - 37.0, q.y + 16.0, 22.0, 22.0), 11.0, Cor(BR, 0.35), 1.2); }
            if at.is_some() && u.botao(r(b.x - 116.0, b.y, 68.0, 30.0), "Tirar", 0, true) { self.cfgp(&[(c, Value::Null)]); }
            if u.botao(b, if at.is_some() { "Trocar" } else { "Escolher" }, 0, true) { self.pedir_cor(c, at.unwrap_or(acento())); }
            if let Some(n) = self.cor_nova(c) { self.cfgp(&[(c, json!(format!("#{n:06x}")))]); }
        }
        y + 54.0 * l.len() as f32 + 18.0
    }
    /// Reguas guardadas como fracao (0 a 1), mostradas em %.
    pub fn fracoes(&mut self, u: &mut Ui, x: f32, y: f32, w: f32, l: &[(&'static str, i64, &str, &str)]) -> f32 {
        self.cartao(u, x, y, w, 54.0 * l.len() as f32);
        for (k, (c, pad, n, d)) in l.iter().enumerate() {
            let q = r(x, y + 54.0 * k as f32, w, 54.0);
            self.linha(u, q, k, None, n, d, 380.0);
            let at = self.cfg.g(c).and_then(|v| v.as_f64());
            let v = at.map_or(*pad as f32, |v| (v * 100.0) as f32);
            u.txt(r(x + w - 66.0, q.y, 50.0, 54.0), &format!("{v:.0}%"), 12.0, 600, Cor(BR, if at.is_some() { 0.8 } else { 0.4 }), Al::D);
            if let Some(n) = u.regua(id(c), x + w - 280.0, q.y + 27.0, 200.0, v, 0.0, 100.0) { self.cfgp(&[(c, json!(n as f64 / 100.0))]); }
            if at.is_some() && u.botao(r(x + w - 364.0, q.y + 12.0, 66.0, 30.0), "Padrão", 0, true) { self.cfgp(&[(c, Value::Null)]); }
        }
        y + 54.0 * l.len() as f32 + 18.0
    }

    // estilo -----------------------------------------------------------------------
    pub fn p_estilo(&mut self, u: &mut Ui, x: f32, y: f32, w: f32) -> f32 {
        let mut y = self.titulo(u, x, y, w, "Estilo", "Cor, forma e tamanho de cada parte. O que você não mexer continua seguindo o tema.");
        y = self.abas(u, x, y, &["Geral", "Dock", "Barra", "Ilha", "Menus e painéis"]);
        let uso = self.cfg.s("visual", "");
        if !uso.is_empty() { u.ret(r(x, y, w, 40.0), 10.0, Cor(AMARELO, 0.12)); u.txt(r(x + 16.0, y, w - 150.0, 40.0), &format!("O visual {uso} está por cima destas opções"), 12.5, 500, Cor(BR, 0.9), Al::E); if u.botao(r(x + w - 104.0, y + 5.0, 94.0, 30.0), "Desligar", 0, true) { self.cfgp(&[("visual", json!(""))]); } y += 54.0; }
        match self.aba {
            0 => {
                y = self.rotulo(u, x, y, "Tema que segue");
                y = self.segs(u, x, y, w, &[("tema_segue", "De onde vem a cor", "Barra, dock, ilha e painéis combinam com a capa ou com o papel. Sem música, vale o papel", &[("nada", "A que escolhi"), ("musica", "Capa da música"), ("papel", "Papel de parede")])]);
                if self.cfg.s("tema_segue", "nada") != "nada" { y = self.chaves(u, x, y, w, &[("tema_segue_fundo", true, None, "Pintar os fundos também", "Desligado, só o destaque muda de cor"), ("tema_segue_icones", true, None, "Pintar os ícones também", "Dock e Programas"), ("tema_segue_mesa", true, None, "Pintar os da área de trabalho", "Mudam uns segundos depois, quando a cor firma")]); }
                y = self.acentos(u, x, y, w);
                y = self.rotulo(u, x, y, "Letras da interface");
                self.cartao(u, x, y, w, 54.0);
                let f = self.cfg.s("fonte", "");
                self.linha(u, r(x, y, w, 54.0), 0, None, "Fonte", if f.is_empty() { "Inter, a padrão" } else { &f }, 330.0);
                if self.est.fontes.is_empty() { self.est.fontes = u.fontes(); }
                let l = self.est.fontes.clone();
                let mut nova = None;
                let at = l.iter().position(|n| *n == f);
                if u.bt_divisa(r(x + w - 324.0, y + 12.0, 34.0, 30.0), 2, !l.is_empty()) { nova = Some(match at { Some(0) => String::new(), Some(k) => l[k - 1].clone(), None => l[l.len() - 1].clone() }); }
                if u.bt_divisa(r(x + w - 284.0, y + 12.0, 34.0, 30.0), 0, !l.is_empty()) { nova = Some(match at { Some(k) if k + 1 < l.len() => l[k + 1].clone(), Some(_) => String::new(), None => l[0].clone() }); }
                let mut t = self.campos.remove("fonte").unwrap_or_default();
                if u.campo(id("fonte"), r(x + w - 242.0, y + 11.0, 150.0, 32.0), &mut t, "Digite o nome", None).is_some() { let b = t.to_lowercase(); if b.len() > 2 { nova = l.iter().find(|n| n.to_lowercase() == b).or_else(|| l.iter().find(|n| n.to_lowercase().starts_with(&b))).cloned(); } }
                self.campos.insert("fonte", t);
                if u.botao(r(x + w - 84.0, y + 12.0, 70.0, 30.0), "Padrão", 0, !f.is_empty()) { nova = Some(String::new()); }
                if let Some(n) = nova { if n != f { self.cfgp(&[("fonte", json!(n))]); } }
                y += 72.0;
                y = self.reguas(u, x, y, w, &[("fonte_tam", 100, "Tamanho das letras", "", 80.0, 125.0, "%")]);
                y = self.rotulo(u, x, y, "Guardar");
                self.cartao(u, x, y, w, 58.0);
                self.linha(u, r(x, y, w, 58.0), 0, None, "Guardar tudo isto como um visual", "Vira um script que você pode trocar e compartilhar", 190.0);
                if u.botao(r(x + w - 174.0, y + 13.0, 160.0, 32.0), "Guardar", 1, true) { let s = crate::visual::do_atual(&barra::Cfg::ler(), "Meu estilo", ""); if self.vis_guardar("Meu estilo", &s).is_some() { self.dizer("Guardado em Visuais".into(), true); } }
                y += 76.0;
                if u.botao(r(x, y, 210.0, 34.0), "Voltar tudo ao padrão", 0, true) { self.modal = Some(Modal { titulo: "Voltar o estilo ao padrão?".into(), texto: "Cores, formas, fonte e tamanhos voltam ao que vieram. Seus visuais, plugins e animações ficam guardados.".into(), itens: vec![], botao: "Voltar".into(), perigo: true, acao: Acao::EstiloPadrao }); }
                y + 44.0
            }
            1 => {
                y = self.segs(u, x, y, w, &[("dock_lado", "Lugar", "", &[("baixo", "Embaixo"), ("cima", "Em cima"), ("esquerda", "Esquerda"), ("direita", "Direita")])]);
                y = self.segs(u, x, y, w, &[("dock_mouse", "Ao passar o mouse", "", &[("lupa", "Lupa"), ("subir", "Subir"), ("luz", "Luz"), ("girar", "Girar"), ("nada", "Nada")]), ("dock_pulo", "Ao abrir um programa", "", &[("pular", "Pular"), ("crescer", "Crescer"), ("girar", "Girar"), ("piscar", "Piscar"), ("tremer", "Tremer"), ("nada", "Nada")])]);
                y = self.cores(u, x, y, w, &[("dock_cor", "Cor do fundo", ""), ("dock_cor2", "Segunda cor", "Degradê para o outro lado"), ("dock_borda", "Borda", "Com um brilho em volta"), ("dock_ponto", "Marca dos abertos", "")]);
                y = self.fracoes(u, x, y, w, &[("dock_opac", 60, "Opacidade do fundo", "0 deixa só os ícones")]);
                self.reguas(u, x, y, w, &[("dock_tam", 44, "Tamanho dos ícones", "", 30.0, 72.0, ""), ("dock_zoom", 55, "Força da lupa", "", 0.0, 100.0, "%"), ("dock_vao", 6, "Espaço entre eles", "", 0.0, 24.0, ""), ("dock_canto", 68, "Cantos", "", 0.0, 100.0, "%"), ("dock_baixo", 7, "Distância da borda", "", 0.0, 40.0, "")])
            }
            2 => {
                y = self.segs(u, x, y, w, &[("barra_forma", "Formato", "", &[("inteira", "De ponta a ponta"), ("flutuante", "Flutuante")])]);
                let fl = self.cfg.s("barra_forma", "inteira") == "flutuante";
                y = if fl { self.reguas(u, x, y, w, &[("barra_alt", 32, "Altura", "", 24.0, 52.0, ""), ("barra_folga", 8, "Distância das bordas", "", 2.0, 24.0, ""), ("barra_canto", 70, "Cantos", "", 0.0, 100.0, "%")]) } else { self.reguas(u, x, y, w, &[("barra_alt", 32, "Altura", "", 24.0, 52.0, "")]) };
                y = self.cores(u, x, y, w, &[("barra_cor", "Cor do fundo", ""), ("barra_cor2", "Segunda cor", "Degradê para a direita"), ("barra_texto", "Textos e ícones", ""), ("barra_borda", "Borda", "")]);
                y = self.fracoes(u, x, y, w, &[("barra_opac", 60, "Opacidade do fundo", "0 deixa só os itens")]);
                y = self.rotulo(u, x, y, "Ordem dos itens, do canto direito para o meio");
                let mut o = topo::ordem_nomes(&self.cfg);
                self.cartao(u, x, y, w, 44.0 * o.len() as f32);
                let mut troca = None;
                for (k, n) in o.iter().enumerate() {
                    let q = r(x, y + 44.0 * k as f32, w, 44.0);
                    self.linha(u, q, k, None, topo::ITENS.iter().find(|i| i.0 == n).map_or("", |i| i.1), "", 120.0);
                    if u.bt_divisa(r(x + w - 92.0, q.y + 7.0, 36.0, 30.0), 3, k > 0) { troca = Some((k, k - 1)); }
                    if u.bt_divisa(r(x + w - 50.0, q.y + 7.0, 36.0, 30.0), 1, k + 1 < o.len()) { troca = Some((k, k + 1)); }
                }
                let y2 = y + 44.0 * o.len() as f32 + 18.0;
                if let Some((a, b)) = troca { o.swap(a, b); self.cfgp(&[("barra_ordem", json!(o))]); }
                y2
            }
            3 => {
                y = self.segs(u, x, y, w, &[("ilha_forma", "Formato", "", &[("pilula", "Flutuante"), ("notch", "Notch")]), ("ilha_cor", "Fundo", "", &[("musica", "Música"), ("vidro", "Vidro"), ("preta", "Preta"), ("propria", "Minha cor")])]);
                y = self.cores(u, x, y, w, &[("ilha_tinta", "Minha cor", "Vale com o fundo Minha cor"), ("ilha_tinta2", "Segunda cor", "Degradê"), ("ilha_texto", "Textos e ícones", ""), ("ilha_borda", "Borda", "")]);
                self.reguas(u, x, y, w, &[("ilha_opac", 100, "Opacidade", "", 20.0, 100.0, "%"), ("ilha_larg", 520, "Largura máxima com letra", "", 260.0, 600.0, ""), ("aviso_tempo", 5, "Tempo das notificações", "", 2.0, 15.0, " s")])
            }
            _ => {
                y = self.cores(u, x, y, w, &[("painel_cor", "Cor do fundo", "Menus, central, som, tarefas e nomes do dock"), ("painel_borda", "Borda", "")]);
                y = self.fracoes(u, x, y, w, &[("painel_opac", 97, "Opacidade", "")]);
                y = self.reguas(u, x, y, w, &[("painel_canto", 100, "Cantos", "0 deixa reto", 0.0, 180.0, "%"), ("alttab_tam", 168, "Tamanho das prévias do Alt+Tab", "", 90.0, 320.0, ""), ("forca", 45, "Força do vidro", "", 0.0, 100.0, "%")]);
                self.chaves(u, x, y, w, &[("vidro", true, None, "Vidro fosco", "Desfoca o que está atrás")])
            }
        }
    }
    pub fn est_padrao(&mut self) {
        const L: &[&str] = &["dock_lado", "dock_mouse", "dock_pulo", "dock_cor", "dock_cor2", "dock_borda", "dock_ponto", "dock_opac", "dock_tam", "dock_zoom", "dock_vao", "dock_canto", "dock_baixo", "barra_forma", "barra_alt", "barra_folga", "barra_canto", "barra_cor", "barra_cor2", "barra_texto", "barra_borda", "barra_opac", "barra_ordem", "ilha_forma", "ilha_cor", "ilha_tinta", "ilha_tinta2", "ilha_texto", "ilha_borda", "ilha_opac", "ilha_larg", "painel_cor", "painel_borda", "painel_opac", "painel_canto", "alttab_tam", "forca", "fonte", "fonte_tam", "tema_segue", "tema_segue_fundo", "anim_ritmo", "anim_mola", "prog_forma", "prog_passa", "prog_grade", "prog_tam", "prog_colunas", "prog_larg", "prog_linhas", "prog_cor", "prog_opac", "prog_segue", "prog_nomes", "prog_vao", "prog_texto", "prog_canto", "prog_anim"];
        let v: Vec<(&str, Value)> = L.iter().map(|k| (*k, Value::Null)).collect();
        self.cfgp(&v);
        self.dizer("Estilo de volta ao padrão".into(), true);
    }

    // programas ----------------------------------------------------------------------
    pub fn p_programas(&mut self, u: &mut Ui, x: f32, y: f32, w: f32) -> f32 {
        let mut y = self.titulo(u, x, y, w, "Programas", "A tela que abre pelo primeiro botão do dock. Também dá para trocar o formato nela, no botão ao lado da busca.");
        let at = self.cfg.s("prog_forma", "tela");
        let l = (w - 36.0) / 4.0;
        let h = l * 0.6;
        for (k, (n, nome)) in crate::programas::FORMAS.iter().enumerate() {
            let q = r(x + (k % 4) as f32 * (l + 12.0), y + (k / 4) as f32 * (h + 34.0), l, h);
            let (s, c) = u.area(q);
            let sel = at == *n;
            self.mini_programas(u, q, n);
            if s { u.ret(q, 12.0, Cor(0xffffff, 0.05)); }
            if sel { u.borda(q.dentro(-3.0), 15.0, Cor(acento(), 1.0), 2.0); }
            u.txt(r(q.x, q.y + h + 7.0, q.w, 18.0), nome, 12.0, if sel { 600 } else { 500 }, Cor(BR, if sel { 1.0 } else { 0.65 }), Al::C);
            if c { self.cfgp(&[("prog_forma", json!(n))]); }
        }
        y += 2.0 * (h + 34.0) + 6.0;
        if u.botao(r(x, y, 130.0, 34.0), "Abrir para ver", 1, self.ligada) { fundo::a_barra("programas"); }
        y += 50.0;
        y = self.segs(u, x, y, w, &[("tecla_win", "Tecla Windows", "Sozinha. Com outra tecla continua igual", &[("busca", "Busca"), ("programas", "Programas"), ("iniciar", "Menu Iniciar")])]);
        y = self.chaves(u, x, y, w, &[("win_jogo", true, None, "Travar a tecla Windows em tela cheia", "Apertar sem querer não tira você do jogo")]);
        y = self.segs(u, x, y, w, &[("prog_passa", "Para ver mais programas", "Em páginas, só a que aparece é carregada", &[("lado", "Páginas para o lado"), ("baixo", "Rolar para baixo")])]);
        if self.cfg.s("prog_passa", "lado") == "lado" { y = self.segs(u, x, y, w, &[("prog_grade", "Quantos por página", "Colunas x linhas", crate::programas::GRADES)]); }
        y = self.reguas(u, x, y, w, &[("prog_tam", 60, "Tamanho dos ícones", "", 32.0, 96.0, ""), ("prog_vao", 100, "Espaço entre eles", "", 70.0, 160.0, "%"), ("prog_colunas", 0, "Ícones por linha", "0 escolhe sozinho. Vale na tela cheia, com páginas em Auto", 0.0, 14.0, ""), ("prog_larg", 400, "Largura", "Vale na lateral e no menu", 300.0, 700.0, "")]);
        y = self.chaves(u, x, y, w, &[("prog_linhas", true, None, "Lateral em lista", "Desligado, a lateral mostra só os ícones"), ("prog_nomes", true, None, "Nomes dos programas", ""), ("prog_segue", false, None, "Ícones com a mesma cor do dock", "Desligado, ficam nas cores de verdade")]);
        y = self.cores(u, x, y, w, &[("prog_cor", "Cor do fundo", ""), ("prog_texto", "Cor dos textos", "")]);
        y = self.fracoes(u, x, y, w, &[("prog_opac", 60, "Opacidade do fundo", "Menor deixa o vidro mais claro")]);
        y = self.reguas(u, x, y, w, &[("prog_canto", 100, "Cantos", "", 0.0, 180.0, "%")]);
        self.segs(u, x, y, w, &[("prog_anim", "Como aparece", "", &[("auto", "Automático"), ("surgir", "Surgir"), ("subir", "Subir"), ("zoom", "Zoom")])])
    }
    fn mini_programas(&self, u: &mut Ui, q: R, n: &str) {
        let fx = std::mem::replace(&mut u.fixo, true);
        u.degrade(q, 12.0, Cor(mistura(acento(), 0x05060c, 0.6), 1.0), Cor(mistura(acento(), 0x05060c, 0.86), 1.0), false);
        u.recortar(q);
        u.ret(r(q.x + q.w * 0.3, q.y + q.h - 10.0, q.w * 0.4, 7.0), 3.0, Cor(0xffffff, 0.2));
        let f = Cor(0x101014, 0.72);
        let p = match n { "tela" => q, "esquerda" => r(q.x + 4.0, q.y + 4.0, q.w * 0.3, q.h - 8.0), "direita" => r(q.x + q.w * 0.7 - 4.0, q.y + 4.0, q.w * 0.3, q.h - 8.0), "menu" => r(q.x + q.w * 0.22, q.y + q.h * 0.26, q.w * 0.56, q.h * 0.6 - 2.0), "janela" => r(q.x + q.w * 0.2, q.y + q.h * 0.13, q.w * 0.6, q.h * 0.68), _ => r(q.x + q.w * 0.27, q.y + q.h * 0.16, q.w * 0.46, q.h * 0.56) };
        let cheia = n == "tela";
        u.ret(p, if cheia { 12.0 } else { 6.0 }, f);
        let (cx, bl) = (p.x + p.w / 2.0, if cheia { p.w * 0.3 } else { p.w - 12.0 });
        u.ret(r(cx - bl / 2.0, p.y + 6.0, bl, 6.0), 3.0, Cor(0xffffff, 0.2));
        const C: [u32; 6] = [0x1f9bff, 0xff7a45, 0x30d158, 0xbf5af2, 0xff4f8b, 0xffb340];
        if matches!(n, "esquerda" | "direita" | "lista") { for k in 0..((p.h - 18.0) / 9.0) as usize { let y = p.y + 17.0 + k as f32 * 9.0; u.ret(r(p.x + 6.0, y, 6.0, 6.0), 1.8, Cor(C[k % 6], 1.0)); u.ret(r(p.x + 15.0, y + 1.8, (p.w - 22.0) * [0.8, 0.5, 0.65][k % 3], 2.6), 1.3, Cor(0xffffff, 0.45)); } }
        else { let n2 = if cheia { 7 } else { 5 }; let g = (p.w - if cheia { 40.0 } else { 14.0 }) / n2 as f32; let li = if cheia { 3 } else { ((p.h - 20.0) / 13.0) as usize }; for k in 0..n2 * li { u.ret(r(cx - g * n2 as f32 / 2.0 + (k % n2) as f32 * g + g / 2.0 - 4.0, p.y + 18.0 + (k / n2) as f32 * 13.0, 8.0, 8.0), 2.4, Cor(C[(k * 5 + 1) % 6], 0.95)); } if cheia { for k in 0..3 { u.bola(cx + (k as f32 - 1.0) * 7.0, p.y + p.h - 16.0, 1.8, Cor(0xffffff, if k == 0 { 0.95 } else { 0.35 })); } } }
        u.soltar();
        u.borda(q, 12.0, Cor(0xffffff, 0.1), 1.0);
        u.fixo = fx;
    }

    // animacoes ---------------------------------------------------------------------
    pub fn p_animacoes(&mut self, u: &mut Ui, x: f32, y: f32, w: f32) -> f32 {
        let mut y = self.titulo(u, x, y, w, "Animações", "Passe o mouse para ver. Cada momento pode ter a sua, pronta ou feita por você.");
        y = self.abas(u, x, y, &["Minimizar", "Abrir", "Fechar", "Criar a minha", "Ritmo"]);
        self.est.tempo += u.dt.min(0.05);
        if self.aba == 3 { return self.criar_anim(u, x, y, w); }
        if self.aba == 4 {
            y = self.chaves(u, x, y, w, &[("anim_janelas", true, None, "Animar janelas", "Abrir, fechar, minimizar e restaurar")]);
            y = self.reguas(u, x, y, w, &[("anim_ritmo", 100, "Velocidade de tudo", "Dock, ilha, menus e janelas", 40.0, 250.0, "%"), ("anim_mola", 50, "Balanço", "Mais alto fica mais elástico", 0.0, 100.0, "%")]);
            return self.segs(u, x, y, w, &[("dock_mouse", "Dock ao passar o mouse", "", &[("lupa", "Lupa"), ("subir", "Subir"), ("luz", "Luz"), ("girar", "Girar"), ("nada", "Nada")]), ("dock_pulo", "Dock ao abrir um programa", "", &[("pular", "Pular"), ("crescer", "Crescer"), ("girar", "Girar"), ("piscar", "Piscar"), ("tremer", "Tremer"), ("nada", "Nada")])]);
        }
        let (ch, pad) = anima::VEZES[self.aba];
        let at = self.cfg.s(ch, pad);
        let mut l = anima::prontas();
        if self.aba > 0 { l.retain(|a| !a.genio); }
        let n0 = l.len();
        l.extend(anima::minhas(&self.cfg));
        let cw = (w - 36.0) / 4.0;
        let h = cw * 0.62;
        let mut y0 = y;
        for (k, a) in l.iter().enumerate() {
            if k == n0 { y0 += n0.div_ceil(4) as f32 * (h + 36.0) + 4.0; y0 = self.rotulo(u, x, y0, "Feitas por você"); }
            let i = if k >= n0 { k - n0 } else { k };
            let q = r(x + (i % 4) as f32 * (cw + 12.0), y0 + (i / 4) as f32 * (h + 36.0), cw, h);
            let (s, c) = u.area(q);
            let sel = at == a.id;
            let t = if (s || sel) && a.ms > 1.0 { u.animando = true; let c = (a.ms / 1000.0).max(0.2) * if s { 1.0 } else { 1.2 }; let f = (self.est.tempo % (2.0 * c + 1.1)) / c; if f < 0.35 { 0.0 } else if f < 1.35 { f - 0.35 } else if f < 1.35 + 0.35 / c { 1.0 } else { (1.0 - (f - 1.35 - 0.35 / c)).max(0.0) } } else { 0.0 };
            mostrar(u, q, a, t, false, 12.0);
            if sel { u.borda(q.dentro(-3.0), 15.0, Cor(acento(), 1.0), 2.0); }
            u.txt(r(q.x, q.y + h + 7.0, q.w, 18.0), &a.nome, 12.0, if sel { 600 } else { 500 }, Cor(BR, if sel { 1.0 } else { 0.65 }), Al::C);
            if c { self.cfgp(&[(ch, json!(a.id))]); }
        }
        let resto = if l.len() > n0 { l.len() - n0 } else { n0 };
        y0 + resto.div_ceil(4) as f32 * (h + 36.0) + 10.0
    }
    fn criar_anim(&mut self, u: &mut Ui, x: f32, mut y: f32, w: f32) -> f32 {
        let minhas = anima::minhas(&self.cfg);
        let mut a = self.est.an.take().unwrap_or_else(|| { let mut a = anima::prontas().swap_remove(2); a.nome = "Minha animação".into(); a });
        let mut velha = std::mem::take(&mut self.est.an_velha);
        self.cartao(u, x, y, w, 54.0);
        self.linha(u, r(x, y, w, 54.0), 0, None, "Partir de", "Uma pronta ou uma sua, para mudar o que quiser", 330.0);
        let mut todas = anima::prontas(); todas.retain(|a| !a.genio && a.ms > 1.0); todas.extend(minhas.iter().cloned());
        let k = self.est.vez % todas.len();
        u.txt(r(x + w - 292.0, y, 150.0, 54.0), &todas[k].nome, 13.0, 600, Cor(BR, 0.95), Al::C);
        if u.bt_divisa(r(x + w - 330.0, y + 12.0, 34.0, 30.0), 2, true) { self.est.vez = (k + todas.len() - 1) % todas.len(); }
        if u.bt_divisa(r(x + w - 138.0, y + 12.0, 34.0, 30.0), 0, true) { self.est.vez = (k + 1) % todas.len(); }
        if u.botao(r(x + w - 92.0, y + 12.0, 78.0, 30.0), "Usar", 0, true) { a = todas[k].clone(); velha = if a.id.starts_with("minha:") { a.nome.clone() } else { String::new() }; if velha.is_empty() { a.nome = format!("{} 2", a.nome); } self.campos.insert("an_nome", a.nome.clone()); }
        y += 70.0;
        // previa e curva
        let pw = w * 0.56;
        let ph = pw * 0.56;
        u.animando = true;
        let c = a.ms / 1000.0;
        let f = self.est.tempo % (2.0 * c + 1.0);
        let (t, volta) = if f < 0.4 { (0.0, false) } else if f < 0.4 + c { ((f - 0.4) / c, false) } else if f < 0.7 + c { (1.0, false) } else if f < 0.7 + 2.0 * c { ((f - 0.7 - c) / c, true) } else { (1.0, true) };
        mostrar(u, r(x, y, pw, ph), &a, t, volta, 14.0);
        let cq = r(x + pw + 14.0, y, w - pw - 14.0, ph);
        self.cartao(u, cq.x, cq.y, cq.w, cq.h);
        u.txt(r(cq.x + 14.0, cq.y + 10.0, cq.w - 28.0, 18.0), "Curva: puxe as bolinhas", 12.0, 600, Cor(BR, 0.6), Al::E);
        let g = r(cq.x + 34.0, cq.y + 62.0, cq.w - 68.0, cq.h - 124.0);
        u.ret(g, 6.0, Cor(BR, 0.05));
        let pt = |x: f32, y: f32| (g.x + g.w * x, g.y + g.h * (1.0 - y));
        let pts: Vec<(f32, f32)> = (0..=40).map(|k| { let t = k as f32 / 40.0; pt(t, anima::curva(&a.c, t)) }).collect();
        let (p1, p2) = (pt(a.c[0], a.c[1]), pt(a.c[2], a.c[3]));
        u.risco(pt(0.0, 0.0), p1, Cor(BR, 0.3), 1.2); u.risco(pt(1.0, 1.0), p2, Cor(BR, 0.3), 1.2);
        u.trilha(&pts, Cor(acento(), 1.0), 3.0);
        if !u.baixo { self.est.puxa = None; }
        for (n, p) in [(0u8, p1), (1, p2)] {
            let s = r(p.0 - 12.0, p.1 - 12.0, 24.0, 24.0).tem(u.mouse);
            if s { u.mao = true; if u.baixo && self.est.puxa.is_none() { self.est.puxa = Some(n); } }
            u.bola(p.0, p.1, if s || self.est.puxa == Some(n) { 9.0 } else { 7.5 }, Cor(0xfffffe, 1.0)); u.bola(p.0, p.1, 4.0, Cor(acento(), 1.0));
        }
        if let Some(n) = self.est.puxa { let i = n as usize * 2; a.c[i] = ((u.mouse.0 - g.x) / g.w).clamp(0.0, 1.0); a.c[i + 1] = (1.0 - (u.mouse.1 - g.y) / g.h).clamp(-0.6, 1.7); }
        y += ph + 18.0;
        // reguas
        let mut l: Vec<(&str, &str, &str, f32, f32, f32, &mut f32, f32, &str)> = vec![
            ("an_ms", "Duração", "", 60.0, 1200.0, 1.0, &mut a.ms, 0.0, " ms"), ("an_ic", "Vai até o ícone do dock", "0 fica no lugar, 100 entra no ícone", 0.0, 100.0, 100.0, &mut a.icone, 0.0, "%"),
            ("an_ex", "Largura no fim", "", 1.0, 160.0, 100.0, &mut a.ex, 0.0, "%"), ("an_ey", "Altura no fim", "", 1.0, 160.0, 100.0, &mut a.ey, 0.0, "%"),
            ("an_dx", "Anda para o lado", "", -100.0, 100.0, 100.0, &mut a.dx, 0.0, "%"), ("an_dy", "Anda para baixo", "Negativo sobe", -100.0, 100.0, 100.0, &mut a.dy, 0.0, "%"),
            ("an_in", "Inclinação", "", -100.0, 100.0, 100.0, &mut a.incl, 0.0, "%"), ("an_on", "Onda", "", 0.0, 20.0, 100.0, &mut a.onda, 0.0, "%"), ("an_op", "Opacidade no fim", "", 0.0, 100.0, 100.0, &mut a.op, 0.0, "%")];
        self.cartao(u, x, y, w, 50.0 * l.len() as f32);
        for (k, (i, n, d, de, ate, mul, v, _, s)) in l.iter_mut().enumerate() {
            let q = r(x, y + 50.0 * k as f32, w, 50.0);
            self.linha(u, q, k, None, n, d, 320.0);
            let z = **v * *mul;
            u.txt(r(x + w - 80.0, q.y, 66.0, 50.0), &format!("{z:.0}{s}"), 12.0, 600, Cor(BR, 0.7), Al::D);
            if let Some(n) = u.regua(id(i), x + w - 296.0, q.y + 25.0, 206.0, z, *de, *ate) { **v = n / *mul; }
        }
        y += 50.0 * l.len() as f32 + 18.0;
        drop(l);
        a.genio = false;
        // guardar
        self.cartao(u, x, y, w, 58.0);
        let mut nome = self.campos.remove("an_nome").unwrap_or_else(|| a.nome.clone());
        u.campo(id("an_nome"), r(x + 14.0, y + 12.0, 240.0, 34.0), &mut nome, "Nome", None);
        a.nome = nome.trim().chars().take(30).collect();
        self.campos.insert("an_nome", nome);
        let pode = !a.nome.is_empty();
        let existe = minhas.iter().any(|m| m.nome == velha);
        if u.botao(r(x + 264.0, y + 13.0, 92.0, 32.0), "Salvar", 1, pode) {
            let mut l: Vec<Value> = minhas.iter().filter(|m| m.nome != velha && m.nome != a.nome).map(|m| m.json()).collect();
            l.push(a.json());
            let (de, para) = (format!("minha:{velha}"), format!("minha:{}", a.nome));
            let mut m: Vec<(&str, Value)> = vec![("animacoes", json!(l))];
            if !velha.is_empty() { for (k, p) in anima::VEZES { if self.cfg.s(k, p) == de { m.push((k, json!(para))); } } }
            self.cfgp(&m);
            velha = a.nome.clone();
            self.dizer("Salva. Escolha onde usar ao lado".into(), true);
        }
        for (k, n) in ["Minimizar", "Abrir", "Fechar"].iter().enumerate() { let em = self.cfg.s(anima::VEZES[k].0, anima::VEZES[k].1) == format!("minha:{velha}") && !velha.is_empty(); if u.botao(r(x + w - 300.0 + 98.0 * k as f32, y + 13.0, 92.0, 32.0), n, if em { 1 } else { 0 }, existe) { self.cfgp(&[(anima::VEZES[k].0, json!(format!("minha:{velha}")))]); } }
        y += 72.0;
        if existe && u.botao(r(x, y, 150.0, 34.0), "Apagar esta", 0, true) { let l: Vec<Value> = minhas.iter().filter(|m| m.nome != velha).map(|m| m.json()).collect(); self.cfgp(&[("animacoes", json!(l))]); velha.clear(); self.dizer("Apagada".into(), true); }
        self.est.an = Some(a);
        self.est.an_velha = velha;
        y + 44.0
    }

    // letras -----------------------------------------------------------------------
    fn lt_ler(&mut self) {
        self.est.letra = std::fs::read_to_string(ajustes::dados().join("letra_atual.json")).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or(Value::Null);
        let mut l: Vec<String> = std::fs::read_dir(letras::pasta()).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("lrc"))).filter_map(|p| Some(p.file_stem()?.to_string_lossy().into_owned())).collect();
        l.sort_by_key(|s| s.to_lowercase());
        self.est.meus = l;
    }
    pub fn p_letras(&mut self, u: &mut Ui, x: f32, y: f32, w: f32) -> f32 {
        let mut y = self.titulo(u, x, y, w, "Letras", "Só entram letras com tempo, para acompanhar a música. O que é achado fica guardado no PC.");
        y = self.rotulo(u, x, y, "Tocando agora");
        self.cartao(u, x, y, w, 108.0);
        let j = self.est.letra.clone();
        let (t, a) = (j["titulo"].as_str().unwrap_or("").to_string(), j["artista"].as_str().unwrap_or("").to_string());
        if t.is_empty() { u.txt(r(x + 16.0, y, w - 32.0, 108.0), "Toque uma música para ver a letra dela aqui", 13.0, 500, Cor(BR, 0.55), Al::C); } else {
            u.txt(r(x + 16.0, y + 12.0, w - 240.0, 20.0), &t, 14.5, 600, Cor(BR, 0.96), Al::E);
            let s = match (j["versos"].as_u64(), j["de"].as_str()) { (None, _) => format!("{a} · procurando..."), (Some(0), _) => format!("{a} · sem letra com tempo em nenhum lugar"), (Some(n), Some(d)) => format!("{a} · {n} versos, de {d}"), _ => a.clone() };
            u.txt(r(x + 16.0, y + 32.0, w - 240.0, 18.0), &s, 12.0, 400, Cor(BR, 0.55), Al::E);
            let v = letras::ajuste(&a, &t);
            u.txt(r(x + 16.0, y + 66.0, 220.0, 32.0), &if v == 0.0 { "Tempo certo".to_string() } else if v > 0.0 { format!("Adiantada {v:.2} s").replace('.', ",") } else { format!("Atrasada {:.2} s", -v).replace('.', ",") }, 12.5, 500, Cor(BR, 0.7), Al::E);
            let bx = x + 150.0;
            for (k, (n, d)) in [("-1 s", -1.0), ("-0,25", -0.25), ("+0,25", 0.25), ("+1 s", 1.0)].iter().enumerate() { if u.botao(r(bx + 70.0 * k as f32, y + 66.0, 64.0, 30.0), n, 0, true) { letras::ajustar(&a, &t, v + d); } }
            if v != 0.0 && u.botao(r(bx + 284.0, y + 66.0, 60.0, 30.0), "Zerar", 0, true) { letras::ajustar(&a, &t, 0.0); }
            if u.botao(r(x + w - 214.0, y + 14.0, 200.0, 32.0), "Usar um arquivo .lrc", 1, true) { if let Some(f) = escolher(false).filter(|f| f.to_lowercase().ends_with(".lrc")) { let p = letras::pasta(); let _ = std::fs::create_dir_all(&p); let n = visuais_pg::limpo_ate(&format!("{} - {t}", a.split(',').next().unwrap_or("")), 120); match std::fs::copy(&f, p.join(format!("{n}.lrc"))) { Ok(_) => { letras::esquecer(&a, &t); self.dizer("Letra colocada nesta música".into(), true); self.lt_ler(); } Err(e) => self.dizer(format!("Não copiou: {e}"), false) } } else { self.dizer("Escolha um arquivo .lrc".into(), false); } }
            if u.botao(r(x + w - 214.0, y + 62.0, 200.0, 32.0), "Procurar de novo", 0, true) { letras::esquecer(&a, &t); self.dizer("Procurando".into(), true); }
        }
        y += 126.0;
        y = self.chaves(u, x, y, w, &[("letra", true, None, "Letra na ilha e no dock", "")]);
        y = self.reguas(u, x, y, w, &[("letra_tempo", 0, "Ajuste para todas", "Positivo adianta. Útil com fone Bluetooth", -2000.0, 2000.0, " ms")]);
        y = self.rotulo(u, x, y, "Onde procurar, nesta ordem");
        let c = Value::Object(self.cfg.v.clone());
        self.cartao(u, x, y, w, 56.0 * (letras::FONTES.len() + 1) as f32);
        self.linha(u, r(x, y, w, 56.0), 0, Some((ic::PASTA, 0xff9f0a)), "Seus arquivos", &format!("{} na pasta letras. Nome: Artista - Música.lrc", self.est.meus.len()), 130.0);
        if u.botao(r(x + w - 114.0, y + 12.0, 100.0, 32.0), "Abrir pasta", 0, true) { let p = letras::pasta(); let _ = std::fs::create_dir_all(&p); crate::acoes::abrir(&p.to_string_lossy(), ""); }
        for (k, (i, n, d)) in letras::FONTES.iter().enumerate() {
            let q = r(x, y + 56.0 * (k + 1) as f32, w, 56.0);
            self.linha(u, q, k + 1, Some((ic::GLOBO, 0x0a84ff)), n, d, 60.0);
            let on = letras::ligada(&c, i);
            if u.chave(id(i) ^ 0x1e, x + w - 58.0, q.y + 15.5, on, true) { let mut l: Vec<String> = c["letra_sem"].as_array().into_iter().flatten().filter_map(|v| v.as_str().map(|s| s.to_string())).filter(|s| s != i).collect(); if on { l.push(i.to_string()); } self.cfgp(&[("letra_sem", json!(l))]); }
        }
        y += 56.0 * (letras::FONTES.len() + 1) as f32 + 10.0;
        y + u.par(x + 4.0, y, w - 8.0, "Cada lugar recebe só o nome da música, o artista e a duração. O Spotify não entra porque a letra dele só sai com o login da sua conta, e guardar isso aqui colocaria a conta em risco.", 12.0, 400, Cor(BR, 0.5)) + 18.0
    }

    // plugins -----------------------------------------------------------------------
    fn pl_ler(&mut self, ja: bool) {
        let p = plugins::pasta();
        let mut a: Vec<(String, std::time::SystemTime)> = std::fs::read_dir(&p).into_iter().flatten().flatten().map(|e| (e.path(), e.metadata().and_then(|m| m.modified()).unwrap_or(std::time::UNIX_EPOCH))).filter(|x| x.0.extension().is_some_and(|x| x == plugins::EXT)).filter_map(|x| Some((x.0.file_stem()?.to_string_lossy().into_owned(), x.1))).collect();
        a.sort_by_key(|x| x.0.to_lowercase());
        self.est.erros = plugins::erros();
        self.est.cfg = plugins::ler();
        for q in &mut self.est.l { q.on = self.est.cfg[&q.arq]["on"] == true; }
        let m = a.iter().fold(5u64, |h, x| h.wrapping_mul(31).wrapping_add(id(&format!("{}{:?}", x.0, x.1))));
        if m == self.est.marca && !ja { return; }
        self.est.marca = m;
        self.est.l = a.into_iter().take(100).map(|(n, _)| { let f = std::fs::read_to_string(plugins::arquivo(&n)).map(|s| plugins::conferir(&s)).unwrap_or_default(); Pl { on: self.est.cfg[&n]["on"] == true, arq: n, f } }).collect();
        self.outra = true;
    }
    pub fn pl_ligar(&mut self, n: &str, on: bool) { plugins::por(n, "on", json!(on)); if on && !self.ligada { self.dizer("Ligue a barra para ver o plugin".into(), true); } self.pl_ler(false); }
    pub fn pl_apagar(&mut self, n: &str) { plugins::por(n, "on", json!(false)); let ok = crate::acoes::para_lixeira(&plugins::arquivo(n)); self.est.abre = None; self.dizer(if ok { "Foi para a Lixeira" } else { "Não apagou" }.into(), ok); self.pl_ler(true); }
    fn pl_pedir(&mut self, v: &Pl) {
        if v.on { return self.pl_ligar(&v.arq, false); }
        if v.f.sites.is_empty() { return self.pl_ligar(&v.arq, true); }
        self.modal = Some(Modal { titulo: format!("Ligar {}?", v.arq), texto: "Este plugin conversa com a internet. Ele só alcança os sites abaixo, e não vê seus arquivos nem outros programas.".into(), itens: v.f.sites.clone(), botao: "Ligar".into(), perigo: false, acao: Acao::LigarPlugin(v.arq.clone()) });
    }
    fn pl_guardar(&mut self, nome: &str, s: &str) -> Option<String> { let n = visuais_pg::limpo(nome); if n.is_empty() { return None; } let n = (1..).map(|k| if k == 1 { n.clone() } else { format!("{n} {k}") }).find(|n| !plugins::arquivo(n).exists())?; match std::fs::write(plugins::arquivo(&n), s) { Ok(()) => { self.pl_ler(true); Some(n) } Err(e) => { self.dizer(format!("Não salvou: {e}"), false); None } } }
    fn pl_mini(&self, u: &mut Ui, q: R, f: &Ficha) {
        let fx = std::mem::replace(&mut u.fixo, true);
        u.degrade(q, 9.0, Cor(mistura(acento(), 0x05060c, 0.6), 1.0), Cor(mistura(acento(), 0x05060c, 0.86), 1.0), false);
        if let Some((w, h, _)) = f.widget { let k = ((q.w - 20.0) / w).min((q.h - 20.0) / h).min(1.0); let d = r(q.x + (q.w - w * k) / 2.0, q.y + (q.h - h * k) / 2.0, w * k, h * k); plugins::desenhar(u, &f.previa, d, k, None); }
        else { u.ret(r(q.x + 10.0, q.y + 12.0, q.w - 20.0, 22.0), 7.0, Cor(0x101014, 0.7)); let l = u.larg(&f.nome, 11.0, 600) + 18.0; u.ret(r(q.x + q.w - 18.0 - l, q.y + 15.0, l, 16.0), 8.0, Cor(acento(), 0.9)); u.txt(r(q.x + q.w - 18.0 - l, q.y + 15.0, l, 16.0), &f.nome, 11.0, 600, Cor(0xfffffe, 1.0), Al::C); for k in 0..3 { u.bola(q.x + 24.0 + 14.0 * k as f32, q.y + 23.0, 2.6, Cor(0xffffff, 0.5)); } }
        u.borda(q, 9.0, Cor(0xffffff, 0.1), 1.0);
        u.fixo = fx;
    }
    pub fn p_plugins(&mut self, u: &mut Ui, x: f32, y: f32, w: f32) -> f32 {
        if let Some(n) = self.est.abre.clone() { if let Some(v) = self.est.l.iter().find(|v| v.arq == n).cloned() { return self.pl_opcoes(u, x, y, w, v); } self.est.abre = None; }
        let mut y = self.titulo(u, x, y, w, "Plugins", ["Um plugin é um arquivo pequeno que coloca um widget na área de trabalho ou um item na barra. Arraste o widget para mudar de lugar; Ctrl e a roda mudam o tamanho.", "Feitos por outras pessoas. Rodam isolados: não veem seus arquivos e só falam com os sites que declararem."][self.aba.min(1)]);
        y = self.abas(u, x, y, &["Meus plugins", "Comunidade"]);
        if self.aba == 1 { return self.pl_deles(u, x, y, w); }
        if u.botao(r(x, y, 120.0, 34.0), "Novo plugin", 1, true) { if let Some(n) = self.pl_guardar("Meu plugin", MODELO) { plugins::por(&n, "on", json!(true)); crate::acoes::abrir("notepad.exe", &format!("\"{}\"", plugins::arquivo(&n).display())); self.dizer("Mude e salve no Bloco de Notas. Aparece na hora".into(), true); } }
        if u.botao(r(x + 128.0, y, 100.0, 34.0), "Abrir pasta", 0, true) { crate::acoes::abrir(&plugins::pasta().to_string_lossy(), ""); }
        if u.botao(r(x + 236.0, y, 110.0, 34.0), "Como fazer", 0, true) { crate::acoes::abrir("notepad.exe", &format!("\"{}\"", plugins::guia().display())); }
        if u.botao(r(x + 354.0, y, 150.0, 34.0), "Trazer os exemplos", 0, true) { plugins::trazer(); self.pl_ler(true); }
        y += 52.0;
        let l = self.est.l.clone();
        if l.is_empty() { self.cartao(u, x, y, w, 84.0); u.txt(r(x, y, w, 84.0), "Nenhum plugin aqui", 13.0, 500, Cor(BR, 0.55), Al::C); return y + 84.0; }
        let cw = (w - 28.0) / 3.0;
        let ch = cw * 0.6;
        for (k, v) in l.iter().enumerate() {
            let q = r(x + (k % 3) as f32 * (cw + 14.0), y + (k / 3) as f32 * (ch + 104.0), cw, ch + 90.0);
            if q.y > 1700.0 || q.y < -q.h { continue; }
            self.cartao(u, q.x, q.y, q.w, q.h);
            if v.on { u.borda(q.dentro(-1.0), 14.0, Cor(acento(), 1.0), 2.0); }
            let m = r(q.x + 6.0, q.y + 6.0, q.w - 12.0, ch - 6.0);
            self.pl_mini(u, m, &v.f);
            let erro = if !v.f.erro.is_empty() { Some(v.f.erro.clone()) } else { self.est.erros[&v.arq].as_str().map(|s| s.to_string()) };
            u.txt(r(q.x + 12.0, q.y + ch + 5.0, q.w - 24.0, 18.0), &v.arq, 13.0, 600, Cor(BR, 0.95), Al::E);
            let d = match &erro { Some(e) => format!("Erro: {e}"), None if v.f.sobre.is_empty() => if v.f.barra { "Item na barra".into() } else { "Widget".into() }, None => v.f.sobre.clone() };
            u.txt(r(q.x + 12.0, q.y + ch + 23.0, q.w - 24.0, 16.0), &d, 11.0, 400, if erro.is_some() { Cor(AMARELO, 1.0) } else { Cor(BR, 0.5) }, Al::E);
            let yb = q.y + ch + 48.0;
            if u.botao(r(q.x + 10.0, yb, 84.0, 30.0), if v.on { "Desligar" } else { "Ligar" }, if v.on { 0 } else { 1 }, v.f.erro.is_empty() || v.on) { self.pl_pedir(v); }
            if u.botao(r(q.x + 100.0, yb, 76.0, 30.0), "Opções", 0, true) { self.est.abre = Some(v.arq.clone()); self.outra = true; u.clique = false; }
            let b = r(q.x + q.w - 42.0, yb, 30.0, 30.0);
            let (s, c) = u.area(b);
            u.ret(b, 8.0, Cor(BR, if s { 0.15 } else { 0.07 })); u.ico(b.x + 15.0, b.y + 15.0, 14.0, ic::COMPARTILHAR, Cor(BR, 0.8));
            if c { self.pl_publicar(v); }
        }
        y + l.len().div_ceil(3) as f32 * (ch + 104.0)
    }
    /// Abre a pagina de publicar ja preenchida. O envio e a pessoa quem faz, com a conta dela.
    fn pl_publicar(&mut self, v: &Pl) {
        if !v.f.erro.is_empty() { return self.dizer("Conserte o erro antes de compartilhar".into(), false); }
        let Ok(s) = std::fs::read_to_string(plugins::arquivo(&v.arq)) else { return };
        let base = format!("{CASA}/issues/new?template=plugin.yml&title={}", crate::hub::url(&format!("[Plugin] {}", v.arq)));
        let cheio = format!("{base}&codigo={}", crate::hub::url(&s));
        if cheio.len() < 7000 { crate::acoes::abrir(&cheio, ""); self.dizer("Confira no GitHub e clique em Create para publicar".into(), true); }
        else { captura::copiar_texto(crate::hwnd(), &s); crate::acoes::abrir(&base, ""); self.dizer("O plugin foi copiado. Cole no campo Código e publique".into(), true); }
    }
    fn pl_opcoes(&mut self, u: &mut Ui, x: f32, y: f32, w: f32, v: Pl) -> f32 {
        if u.botao(r(x, y, 80.0, 30.0), "Voltar", 0, true) { self.est.abre = None; self.outra = true; }
        let mut y = self.titulo(u, x, y + 42.0, w, &v.arq, &v.f.sobre);
        let mw = (w * 0.5).min(420.0);
        self.pl_mini(u, r(x, y, mw, mw * 0.56), &v.f);
        let bx = x + mw + 18.0;
        let mut by = y;
        if u.botao(r(bx, by, 130.0, 34.0), if v.on { "Desligar" } else { "Ligar" }, if v.on { 0 } else { 1 }, v.f.erro.is_empty() || v.on) { self.pl_pedir(&v); }
        if u.botao(r(bx + 138.0, by, 130.0, 34.0), "Editar", 0, true) { crate::acoes::abrir("notepad.exe", &format!("\"{}\"", plugins::arquivo(&v.arq).display())); }
        by += 42.0;
        if u.botao(r(bx, by, 130.0, 34.0), "Criar atalho", 0, true) { let al = format!("plugin:{}", v.arq); let mut l = fundo::meus(&self.pcfg); if !l.iter().any(|x| x["alvo"] == al.as_str()) && l.len() < 40 { l.push(json!({"nome": format!("Ligar ou desligar {}", v.arq), "alvo": al, "tecla": [0, 0]})); self.pap("meus_atalhos", json!(l)); fundo::reler(); } self.entrar(Atalhos); self.dizer("Clique em Definir e aperte as teclas".into(), true); u.clique = false; return y; }
        if u.botao(r(bx + 138.0, by, 130.0, 34.0), "Apagar", 0, true) { self.modal = Some(Modal { titulo: "Apagar este plugin?".into(), texto: "O arquivo vai para a Lixeira do Windows.".into(), itens: vec![v.arq.clone()], botao: "Apagar".into(), perigo: true, acao: Acao::ApagarPlugin(v.arq.clone()) }); }
        by += 46.0;
        let quem = format!("{}{}", if v.f.autor.is_empty() { String::new() } else { format!("Por {}. ", v.f.autor) }, if v.f.sites.is_empty() { "Não usa a internet.".to_string() } else { format!("Fala só com {}.", v.f.sites.join(", ")) });
        u.par(bx, by, w - mw - 20.0, &quem, 12.0, 400, Cor(BR, 0.55));
        y += mw * 0.56 + 20.0;
        let erro = if v.f.erro.is_empty() { self.est.erros[&v.arq].as_str().unwrap_or("").to_string() } else { v.f.erro.clone() };
        if !erro.is_empty() { u.ret(r(x, y, w, 40.0), 10.0, Cor(AMARELO, 0.12)); u.txt(r(x + 16.0, y, w - 32.0, 40.0), &format!("Erro: {erro}"), 12.5, 500, Cor(BR, 0.9), Al::E); y += 54.0; }
        let c = self.est.cfg[&v.arq].clone();
        if v.f.widget.is_some() {
            y = self.rotulo(u, x, y, "Widget");
            self.cartao(u, x, y, w, 108.0);
            self.linha(u, r(x, y, w, 54.0), 0, None, "Tamanho", "", 300.0);
            let t = c["tam"].as_f64().unwrap_or(100.0) as f32;
            u.txt(r(x + w - 66.0, y, 50.0, 54.0), &format!("{t:.0}%"), 12.0, 600, Cor(BR, 0.7), Al::D);
            if let Some(n) = u.regua(id("pl_tam"), x + w - 280.0, y + 27.0, 200.0, t, 40.0, 250.0) { plugins::por(&v.arq, "tam", json!(n)); self.pl_ler(false); }
            self.linha(u, r(x, y + 54.0, w, 54.0), 1, None, "Travar no lugar", "", 60.0);
            let tr = c["trava"] == true;
            if u.chave(id("pl_trava"), x + w - 58.0, y + 68.5, tr, true) { plugins::por(&v.arq, "trava", json!(!tr)); self.pl_ler(false); }
            y += 126.0;
        }
        if v.f.op.is_empty() { return y; }
        y = self.rotulo(u, x, y, "Opções do plugin");
        self.cartao(u, x, y, w, 54.0 * v.f.op.len() as f32);
        let mut novo: Option<(String, Value)> = None;
        for (k, o) in v.f.op.iter().enumerate() {
            let q = r(x, y + 54.0 * k as f32, w, 54.0);
            self.linha(u, q, k, None, &o.nome, "", 330.0);
            let i = id(&format!("{}|{}", v.arq, o.k));
            let at = &c["op"][&o.k];
            let at = if at.is_null() { o.padrao.clone() } else { at.clone() };
            match o.tipo.as_str() {
                "chave" => { let b = at == true; if u.chave(i, x + w - 58.0, q.y + 14.5, b, true) { novo = Some((o.k.clone(), json!(!b))); } }
                "numero" => { let n = at.as_f64().unwrap_or(0.0) as f32; u.txt(r(x + w - 66.0, q.y, 50.0, 54.0), &format!("{n:.0}"), 12.0, 600, Cor(BR, 0.7), Al::D); if let Some(n) = u.regua(i, x + w - 280.0, q.y + 27.0, 200.0, n, o.de as f32, (o.ate as f32).max(o.de as f32 + 1.0)) { novo = Some((o.k.clone(), json!(n as i64))); } }
                "cor" => { let a = crate::visual::hex(at.as_str().unwrap_or("")).unwrap_or(0xffffff); u.bola(x + w - 136.0, q.y + 27.0, 10.0, Cor(a, 1.0)); u.borda(r(x + w - 147.0, q.y + 16.0, 22.0, 22.0), 11.0, Cor(BR, 0.35), 1.2); if u.botao(r(x + w - 112.0, q.y + 12.0, 98.0, 30.0), "Trocar", 0, true) { self.pedir_cor(&format!("{}|{}", v.arq, o.k), a); } if let Some(n) = self.cor_nova(&format!("{}|{}", v.arq, o.k)) { novo = Some((o.k.clone(), json!(format!("#{n:06x}")))); } }
                "lista" => { let n: Vec<&str> = o.lista.iter().map(|s| s.as_str()).collect(); let s = n.iter().position(|x| Some(*x) == at.as_str()).unwrap_or(0); if let Some(k) = u.seg(i, x + w - 14.0, q.y + 13.0, &n, s) { novo = Some((o.k.clone(), json!(n[k]))); } }
                _ => { let ch: &'static str = ["pl0", "pl1", "pl2", "pl3", "pl4", "pl5", "pl6", "pl7"][k % 8]; let mut t = if u.foco == Some(i) { self.campos.remove(ch).unwrap_or_default() } else { at.as_str().unwrap_or("").to_string() }; if u.campo(i, r(x + w - 254.0, q.y + 10.0, 240.0, 34.0), &mut t, "", None).is_some() { novo = Some((o.k.clone(), json!(t))); } self.campos.insert(ch, t); }
            }
        }
        if let Some((k, x)) = novo { let mut m = c["op"].clone(); if !m.is_object() { m = json!({}); } m[k] = x; plugins::por(&v.arq, "op", m); self.pl_ler(false); }
        y + 54.0 * v.f.op.len() as f32 + 18.0
    }
    fn pl_deles(&mut self, u: &mut Ui, x: f32, mut y: f32, w: f32) -> f32 {
        if self.est.deles.is_none() && !self.est.lendo { self.est.lendo = true; self.cor.fundo(|c| c.manda(Msg::Est(EMsg::Deles(buscar_deles())))); }
        if u.botao(r(x, y, 160.0, 34.0), "Compartilhar o meu", 1, true) { self.aba = 0; self.dizer("Clique no botão de compartilhar do plugin que quiser publicar".into(), true); }
        if u.botao(r(x + 168.0, y, 96.0, 34.0), "Atualizar", 0, !self.est.lendo) { self.est.deles = None; }
        y += 52.0;
        let l = match &self.est.deles {
            None => { u.txt(r(x, y, w, 80.0), "Procurando...", 13.0, 500, Cor(BR, 0.5), Al::C); return y + 80.0; }
            Some(Err(e)) => { self.cartao(u, x, y, w, 76.0); u.txt(r(x + 16.0, y, w - 32.0, 76.0), &format!("Não deu para buscar: {e}"), 13.0, 500, Cor(BR, 0.6), Al::C); return y + 76.0; }
            Some(Ok(l)) => l.clone(),
        };
        if l.is_empty() { u.ico(x + w / 2.0, y + 50.0, 36.0, ic::PESSOAS, Cor(BR, 0.22)); u.txt(r(x, y + 80.0, w, 24.0), "Ninguém publicou ainda", 14.0, 600, Cor(BR, 0.7), Al::C); u.txt(r(x, y + 104.0, w, 20.0), "O primeiro pode ser o seu", 12.5, 400, Cor(BR, 0.5), Al::C); return y + 150.0; }
        let cw = (w - 28.0) / 3.0;
        let ch = cw * 0.6;
        for (k, v) in l.iter().enumerate() {
            let q = r(x + (k % 3) as f32 * (cw + 14.0), y + (k / 3) as f32 * (ch + 104.0), cw, ch + 90.0);
            if q.y > 1700.0 || q.y < -q.h { continue; }
            self.cartao(u, q.x, q.y, q.w, q.h);
            self.pl_mini(u, r(q.x + 6.0, q.y + 6.0, q.w - 12.0, ch - 6.0), &v.f);
            u.txt(r(q.x + 12.0, q.y + ch + 5.0, q.w - 70.0, 18.0), &v.nome, 13.0, 600, Cor(BR, 0.95), Al::E);
            u.ico(q.x + q.w - 40.0, q.y + ch + 14.0, 12.0, ic::CORACAO_C, Cor(0xff4f6d, 0.9)); u.txt(r(q.x + q.w - 32.0, q.y + ch + 5.0, 24.0, 18.0), &v.gostam.to_string(), 11.5, 600, Cor(BR, 0.7), Al::E);
            u.txt(r(q.x + 12.0, q.y + ch + 23.0, q.w - 24.0, 16.0), &if v.f.sites.is_empty() { format!("por {} · {}", v.autor, v.f.sobre) } else { format!("por {} · usa {}", v.autor, v.f.sites.join(", ")) }, 11.0, 400, Cor(BR, 0.5), Al::E);
            let yb = q.y + ch + 48.0;
            if u.botao(r(q.x + 10.0, yb, 74.0, 30.0), "Pegar", 1, true) { if let Some(n) = self.pl_guardar(&v.nome, &v.s) { self.aba = 0; if let Some(p) = self.est.l.iter().find(|p| p.arq == n).cloned() { self.pl_pedir(&p); } } }
            if u.botao(r(q.x + 90.0, yb, 92.0, 30.0), "Ver o código", 0, true) { crate::acoes::abrir(&format!("{CASA}/issues/{}", v.num), ""); }
        }
        y + l.len().div_ceil(3) as f32 * (ch + 104.0)
    }
}
const MODELO: &str = "// nome: Meu plugin
// autor: 
// sobre: 

// Tudo que está aqui aparece na página Opções do plugin.
opcoes({
  frase: { nome: 'Frase', padrao: 'Oi!' },
  cor: { nome: 'Cor', padrao: '#ffffff' },
});

// Um widget na área de trabalho. Salve e ele muda na hora.
widget({ largura: 260, altura: 110, quadros: 1 }, (c) => {
  c.fundo();
  c.texto(op.frase, 130, 24, { tamanho: 28, peso: 700, cor: op.cor, lado: 'centro' });
  c.texto('CPU ' + pc.cpu + '%', 130, 66, { tamanho: 13, op: 0.6, lado: 'centro' });
});

// Um item na barra: tire as barras para usar.
// barra(() => musica.tocando ? musica.titulo : 'Sem música');
";
