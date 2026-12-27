//! Pagina "Versoes": escolher o jeito do PC inteiro e acertar os detalhes do que esta em uso.
use super::*;
use crate::{jeitos, plugins};

/// Miniatura da tela em cada versao. `t` e o tempo, para a onda se mexer com o mouse em cima.
fn mini(u: &mut Ui, q: R, id: &str, papel: &str, t: f32) {
    let fx = std::mem::replace(&mut u.fixo, true);
    if papel.is_empty() || !u.foto(papel, q, 13.0) { u.degrade(q, 13.0, Cor(0x3a2d6b, 1.0), Cor(0x0d2540, 1.0), false); }
    let (txt, op) = (if id == "porcelana" { 0x141418 } else { 0xfffffe }, 0.9);
    let (c1, c2, a) = match id { "cristal" => (0x0b0b0f, 0x0b0b0f, 0.3), "liquida" => (0x20202c, 0x20202c, 0.36), "obsidiana" => (0x08080c, 0x08080c, 0.88), "porcelana" => (0xf6f2ee, 0xf6f2ee, 0.92), "aurora" => (0x0c7f74, 0x3b34d6, 0.85), _ => (0x1c1c1f, 0x1c1c1f, 0.78) };
    const P: [u32; 5] = [0x8e8e93, 0x1f9bff, 0xff7a45, 0x7683ff, 0x30d158];
    let meio = q.x + q.w / 2.0;
    if id == "mac" || id == "cristal" {
        if id == "mac" { u.ret(r(q.x, q.y, q.w, 11.0), 0.0, Cor(c1, 0.62)); }
        u.ret(r(q.x + 9.0, q.y + 4.0, 22.0, 3.0), 1.5, Cor(txt, 0.8));
        for k in 0..4 { u.bola(q.x + q.w - 10.0 - 8.0 * k as f32, q.y + 5.5, 1.6, Cor(txt, 0.8)); }
        u.ret(r(meio - 24.0, q.y + 2.0, 48.0, 8.0), 4.0, Cor(1, 0.92));
        let d = r(meio - 51.0, q.y + q.h - 25.0, 102.0, 19.0);
        u.ret(d, 6.0, Cor(c1, a));
        u.borda(d, 6.0, Cor(0xffffff, if id == "cristal" { 0.65 } else { 0.22 }), if id == "cristal" { 1.3 } else { 1.0 });
        for (k, p) in P.iter().enumerate() { u.ret(r(d.x + 6.0 + 15.6 * k as f32, d.y + 3.5, 12.0, 12.0), 3.4, Cor(*p, 1.0)); }
        u.ret(r(d.x + d.w - 15.0, d.y + 4.0, 9.0, 11.0), 2.5, Cor(0xd8dbe2, 0.9));
    } else {
        let d = r(meio - q.w * 0.42, q.y + q.h - 27.0, q.w * 0.84, 20.0);
        // o contorno com a onda
        let alto = |x: f32| { let p = (x - d.x) / d.w; let s = |v: f32| { let v = v.clamp(0.0, 1.0); v * v * (3.0 - 2.0 * v) }; s((p - 0.05) / 0.16) * s((0.95 - p) / 0.16) * (3.0 + 9.0 * ((x * 0.12 + t * 2.6).sin() * (x * 0.053 - t * 1.7).cos()).abs()) };
        let g = u.forma(|g| unsafe {
            use windows::Win32::Graphics::Direct2D::Common::*;
            let p = |x: f32, y: f32| windows_numerics::Vector2 { X: x, Y: y };
            let (z, b, dir) = (d.h / 2.0, d.y + d.h, d.x + d.w);
            let cu = |a, b, c| D2D1_BEZIER_SEGMENT { point1: a, point2: b, point3: c };
            g.BeginFigure(p(d.x + z, b), D2D1_FIGURE_BEGIN_FILLED);
            g.AddBezier(&cu(p(d.x - z * 0.333, b), p(d.x - z * 0.333, d.y), p(d.x + z, d.y)));
            let mut x = d.x + z;
            while x < dir - z { g.AddLine(p(x, d.y - alto(x))); x += 1.5; }
            g.AddLine(p(dir - z, d.y));
            g.AddBezier(&cu(p(dir + z * 0.333, d.y), p(dir + z * 0.333, b), p(dir - z, b)));
            g.EndFigure(D2D1_FIGURE_END_CLOSED);
        });
        if let Some(g) = g { let b = u.tinta((d.x, 0.0), (d.x + d.w, 0.0), &[(0.0, Cor(c1, a)), (1.0, Cor(c2, a))], 1.0); u.encher_com(&g, b.as_ref()); u.tracar(&g, Cor(0xffffff, 0.45), 1.0); }
        for (k, p) in P.iter().enumerate() { u.ret(r(d.x + 9.0 + 14.5 * k as f32, d.y + 4.0, 11.5, 11.5), 3.3, Cor(*p, 1.0)); }
        let x = d.x + d.w - 78.0;
        u.ret(r(x, d.y + 5.0, 10.0, 10.0), 3.0, Cor(0xff7ab0, 1.0)); u.ret(r(x + 14.0, d.y + 6.0, 22.0, 3.0), 1.5, Cor(txt, op)); u.ret(r(x + 14.0, d.y + 11.5, 15.0, 2.0), 1.0, Cor(txt, 0.5));
        u.txt(r(x + 38.0, d.y, 24.0, d.h), "9:41", 7.5, 600, Cor(txt, op), Al::C);
        for k in 0..2 { u.ret(r(d.x + d.w - 13.0, d.y + 6.0 + 5.0 * k as f32, 7.0, 3.0), 1.5, Cor(txt, op)); }
        // widgets
        let cards: &[(f32, f32, f32, f32, &str)] = match id { "liquida" => &[(-41.0, 0.0, 39.0, 34.0, "9:41"), (2.0, 0.0, 39.0, 34.0, "24°"), (-41.0, 38.0, 82.0, 16.0, "")], "obsidiana" => &[(-41.0, 0.0, 39.0, 34.0, "9:41"), (-41.0, 38.0, 82.0, 16.0, "")], "porcelana" => &[(-41.0, 0.0, 39.0, 34.0, "9:41"), (2.0, 0.0, 39.0, 34.0, "#")], _ => &[(-41.0, 0.0, 39.0, 34.0, "24°"), (2.0, 0.0, 39.0, 34.0, "o"), (-41.0, 38.0, 82.0, 16.0, "")] };
        for (x, y, w, h, s) in cards {
            let g = r(meio + x, q.y + 12.0 + y, *w, *h);
            let b = u.tinta((g.x, 0.0), (g.x + g.w, 0.0), &[(0.0, Cor(c1, a * 0.85)), (1.0, Cor(c2, a * 0.85))], 1.0);
            u.ret_com(g, 6.0, b.as_ref()); u.borda(g, 6.0, Cor(0xffffff, 0.35), 0.8);
            match *s {
                "" => { u.ret(r(g.x + 4.0, g.y + 3.5, 9.0, 9.0), 2.5, Cor(0xff7ab0, 1.0)); u.ret(r(g.x + 17.0, g.y + 5.0, 28.0, 2.5), 1.2, Cor(txt, op)); u.ret(r(g.x + 17.0, g.y + 9.5, 18.0, 2.0), 1.0, Cor(txt, 0.5)); u.bola(g.x + g.w - 13.0, g.y + 8.0, 4.0, Cor(acento(), 1.0)); }
                "#" => for k in 0..20 { u.bola(g.x + 6.0 + (k % 5) as f32 * 6.8, g.y + 9.0 + (k / 5) as f32 * 6.2, 1.2, Cor(if k == 13 { acento() } else { txt }, op)); },
                "o" => { u.bola(g.x + g.w / 2.0, g.y + g.h / 2.0, 12.0, Cor(1, 0.25)); u.risco((g.x + g.w / 2.0, g.y + g.h / 2.0), (g.x + g.w / 2.0 - 5.0, g.y + 11.0), Cor(txt, 1.0), 1.4); u.risco((g.x + g.w / 2.0, g.y + g.h / 2.0), (g.x + g.w / 2.0 + 8.0, g.y + 13.0), Cor(txt, 1.0), 1.1); }
                s => u.txt(g, s, 11.0, 600, Cor(txt, op), Al::C),
            }
        }
    }
    u.borda(q, 13.0, Cor(0xffffff, 0.1), 1.0);
    u.fixo = fx;
}

impl App {
    pub fn p_versoes(&mut self, u: &mut Ui, x: f32, y: f32, w: f32) -> f32 {
        let mut y = self.titulo(u, x, y, w, "Versões", "O PC inteiro de outro jeito. O que você mudar vale só para a versão em uso.");
        y = self.abas(u, x, y, &["Versões", "Barra e ilha", "Central", "Widgets"]);
        match self.aba { 1 => return self.ver_barra(u, x, y, w), 2 => return self.ver_central(u, x, y, w), 3 => return self.ver_widgets(u, x, y, w), _ => {} }
        let em = jeitos::atual(&self.cfg).id;
        let papel = self.papel.clone();
        let l = (w - 28.0) / 3.0;
        let a = l * 0.6;
        let agora = crate::som::agora() as f32 % 1000.0;
        for (k, j) in jeitos::LISTA.iter().enumerate() {
            let q = r(x + (k % 3) as f32 * (l + 14.0), y + (k / 3) as f32 * (a + 62.0), l, a);
            let (s, c) = u.area(r(q.x, q.y, l, a + 48.0));
            let v = u.mola(id(j.acao), s as u8 as f32, 420.0, 30.0);
            let q2 = q.dentro(-2.0 * v);
            u.carga = 9;
            mini(u, q2, j.id, &papel, if s { agora } else { 1.3 });
            if s && !["mac", "cristal"].contains(&j.id) { u.animando = true; }
            if em == j.id { u.borda(q.dentro(-3.5), 16.0, Cor(acento(), 1.0), 2.0); }
            u.txt(r(q.x + 2.0, q.y + a + 8.0, l - 60.0, 19.0), j.nome, 13.5, if em == j.id { 700 } else { 600 }, Cor(BR, 0.97), Al::E);
            if em == j.id { u.etiqueta(q.x + l - 2.0, q.y + a + 8.0, "Em uso", acento()); }
            u.txt(r(q.x + 2.0, q.y + a + 27.0, l - 4.0, 16.0), j.sobre, 11.5, 400, Cor(BR, 0.55), Al::E);
            if c && em != j.id { self.jeito_usar(j.id); }
        }
        y += 2.0 * (a + 62.0) + 10.0;
        let j = jeitos::atual(&self.cfg);
        y = self.rotulo(u, x, y, &format!("Detalhes: {}", j.nome));
        let liq = jeitos::liquida(&self.cfg);
        if liq {
            y = self.chaves(u, x, y, w, &[("dock_onda", true, None, "Onda do som", "A barra sobe e desce com o que está tocando, em qualquer volume"), ("onda_pc", true, None, "Reagir a todo som do PC", "Jogos, vídeos e chamadas. Desligado, só a música"), ("dock_bolha", true, None, "Bolha no mouse", "O vidro estufa embaixo do ícone"), ("musica_no_dock", true, None, "Música na barra", "Capa, nome e botões. Clique no nome para abrir o player"), ("mus_gira", true, None, "Capa girando", "Como um disco, enquanto a música toca"), ("dock_mus_capa", true, None, "Capa no fundo da música", "A cápsula escura com a capa atrás do nome"), ("dock_hora", true, None, "Relógio na barra", "Clique nele para ver o calendário"), ("dock_lixeira", false, None, "Lixeira na barra", "")]);
        }
        if liq {
            y = self.segs(u, x, y, w, &[("mus_abre", "Clicar na música ou na hora", "O painel nasce da barra e não precisa da ilha", &[("painel", "Abre painel"), ("ilha", "Abre a ilha")])]);
        }
        y = self.segs(u, x, y, w, &[("vidro_tipo", "Vidro", "A lente distorce o que está atrás", &[("fosco", "Fosco"), ("lente", "Lente")])]);
        let mut l: Vec<(&str, i64, &str, &str, f32, f32, &str)> = vec![];
        if self.cfg.s("vidro_tipo", "fosco") == "lente" { l.push(("vidro_lente", 100, "Força da lente", "Quanto as bordas distorcem", 0.0, 200.0, "%")); l.push(("vidro_borrao", 3, "Desfoque", "Zero deixa o vidro limpo", 0.0, 24.0, "")); }
        if liq { l.push(("dock_onda_alto", 100, "Altura da onda", "", 20.0, 180.0, "%")); }
        if !l.is_empty() { y = self.reguas(u, x, y, w, &l); }
        self.cartao(u, x, y, w, 58.0);
        self.linha(u, r(x, y, w, 58.0), 0, None, "Mais ajustes", "Cores, tamanhos e cantos valem só para a versão em uso", 340.0);
        if u.botao(r(x + w - 168.0, y + 13.0, 154.0, 32.0), "Voltar ao original", 0, true) { let ok = jeitos::refazer(); self.cfg = barra::Cfg::ler(); self.vestir(); self.dizer(if ok { format!("{} voltou ao desenho original", j.nome) } else { "Não mudou".into() }, ok); }
        if u.botao(r(x + w - 262.0, y + 13.0, 86.0, 32.0), "Estilo", 0, true) { self.entrar(Estilo); }
        if u.botao(r(x + w - 346.0, y + 13.0, 76.0, 32.0), "Dock", 0, true) { self.entrar(Dock); }
        y + 76.0
    }
    /// Barra de cima, dock e ilha, iguais em qualquer versao.
    fn ver_barra(&mut self, u: &mut Ui, x: f32, y: f32, w: f32) -> f32 {
        let mut y = self.rotulo(u, x, y, "Barra de cima");
        let on = self.cfg.b("mostra_barra", true);
        self.cartao(u, x, y, w, if on { 172.0 } else { 56.0 });
        self.linha(u, r(x, y, w, 56.0), 0, None, "Mostrar a barra", "Funciona em todas as versões", 60.0);
        if u.chave(id("ver_mb"), x + w - 58.0, y + 15.5, on, true) {
            let mut m = vec![("mostra_barra", json!(!on))];
            // primeira vez numa versao liquida: nasce de vidro, com a ilha no meio, como na Cristal
            if !on && self.cfg.g("barra_opac").is_none() && jeitos::liquida(&self.cfg) { m.push(("barra_opac", json!(0.0))); m.push(("ilha_lugar", json!("topo"))); m.push(("ilha_cor", json!("preta"))); }
            self.cfgp(&m);
        }
        if on {
            const E: [(&str, &str, f64, &str); 4] = [("Transparente", "inteira", 0.0, ""), ("Vidro", "inteira", 0.55, ""), ("Flutuante", "flutuante", 0.5, ""), ("Preta", "inteira", 1.0, "#000000")];
            let l = (w - 32.0 - 30.0) / 4.0;
            let (fo, op, co) = (self.cfg.s("barra_forma", "inteira"), self.cfg.f("barra_opac", 0.9), self.cfg.s("barra_cor", ""));
            for (k, (n, f, o, c)) in E.iter().enumerate() {
                let q = r(x + 16.0 + (l + 10.0) * k as f32, y + 60.0, l, 54.0);
                let (s, cl) = u.area(q);
                let sel = fo == *f && (op - o).abs() < 0.02 && co == *c;
                let papel = self.papel.clone();
                if papel.is_empty() || !u.foto(&papel, q, 11.0) { u.degrade(q, 11.0, Cor(0x3a2d6b, 1.0), Cor(0x0d2540, 1.0), false); }
                let b = if *f == "flutuante" { r(q.x + 6.0, q.y + 6.0, q.w - 12.0, 13.0) } else { r(q.x, q.y, q.w, 13.0) };
                let fx = std::mem::replace(&mut u.fixo, true);
                u.ret(b, if *f == "flutuante" { 6.5 } else { 5.0 }, Cor(if c.is_empty() { 0x1c1c1f } else { 1 }, *o as f32));
                u.ret(r(b.x + 7.0, b.y + 5.0, 20.0, 3.0), 1.5, Cor(0xfffffe, 0.9)); for j in 0..3 { u.bola(b.x + b.w - 9.0 - 8.0 * j as f32, b.y + 6.5, 1.8, Cor(0xfffffe, 0.9)); }
                u.ret(r(q.x + 1.0, q.y + q.h - 19.0, q.w - 2.0, 18.0), 9.0, Cor(1, 0.45)); u.txt(r(q.x, q.y + q.h - 19.0, q.w, 18.0), n, 11.0, 600, Cor(0xfffffe, 0.96), Al::C);
                u.fixo = fx;
                if sel { u.borda(q.dentro(-2.5), 13.0, Cor(acento(), 1.0), 2.0); } else if s { u.borda(q, 11.0, Cor(BR, 0.4), 1.2); }
                if cl { self.cfgp(&[("barra_forma", json!(f)), ("barra_opac", json!(o)), ("barra_cor", if c.is_empty() { Value::Null } else { json!(c) }), ("barra_cor2", Value::Null)]); }
            }
            if u.botao(r(x + 16.0, y + 126.0, 150.0, 32.0), "O que aparece", 0, true) { self.entrar(Barra); u.clique = false; return y; }
            if u.botao(r(x + 174.0, y + 126.0, 150.0, 32.0), "Cores e altura", 0, true) { self.entrar(Estilo); self.aba = 2; u.clique = false; return y; }
        }
        y += if on { 190.0 } else { 74.0 };
        y = self.rotulo(u, x, y, "Dock");
        let liq = jeitos::liquida(&self.cfg);
        y = self.chaves(u, x, y, w, &[("mostra_dock", true, None, "Mostrar o dock", "")]);
        y = self.segs(u, x, y, w, &[("dock_lado", "Lugar", if liq { "Dos lados, a música vira só a capa" } else { "" }, &[("baixo", "Embaixo"), ("cima", "Em cima"), ("esquerda", "Esquerda"), ("direita", "Direita")])]);
        if liq {
            y = self.rotulo(u, x, y, "Botões ao lado da música. Também dá para tirar com o botão direito nele");
            let mut l: Vec<(&str, bool, Option<(char, u32)>, &str, &str)> = crate::dock::ICOS.iter().map(|i| (i.0, i.1, None, i.2, if i.0 == "dock_som" { "Rodinha em cima muda o volume do PC" } else { "" })).collect();
            l.push(("dock_hora", true, None, "Hora e data", "Clique abre o calendário"));
            l.push(("dock_ctrl", true, None, "Central de controle", ""));
            y = self.chaves(u, x, y, w, &l);
        }
        y = self.rotulo(u, x, y, "Dynamic Island");
        y = self.chaves(u, x, y, w, &[("mostra_ilha", true, None, "Mostrar a ilha", "")]);
        if self.cfg.b("mostra_ilha", true) {
            y = self.segs(u, x, y, w, &[("ilha_lugar", "Lugar", "Junto do dock ela só aparece quando tem aviso", &[("topo", "Em cima"), ("dock", "Junto do dock")]), ("ilha_mostra", "O que ela mostra parada", "Volume, avisos e downloads aparecem sempre", &[("musica", "Música"), ("hora", "Hora"), ("pc", "PC"), ("avisos", "Só avisos")]), ("ilha_forma", "Formato", "", &[("pilula", "Flutuante"), ("notch", "Notch")]), ("ilha_cor", "Fundo", "", &[("musica", "Música"), ("vidro", "Vidro"), ("preta", "Preta"), ("propria", "Minha cor")])]);
            if u.botao(r(x, y, 170.0, 34.0), "Mais da ilha", 0, true) { self.entrar(Ilha); u.clique = false; return y; }
            y += 52.0;
        }
        y
    }
    /// O que a central mostra.
    fn ver_central(&mut self, u: &mut Ui, x: f32, y: f32, w: f32) -> f32 {
        let mut y = self.segs(u, x, y, w, &[("central_forma", "Formato", "", &[("grade", "Botões"), ("cartoes", "Cartões")])]);
        if !crate::cartoes::em_uso(&self.cfg) { u.txt(r(x + 4.0, y - 6.0, w, 20.0), "Em Cartões dá para escolher cada parte da central.", 12.0, 400, Cor(BR, 0.55), Al::E); return y + 30.0; }
        y = self.rotulo(u, x, y, "Partes");
        y = self.chaves(u, x, y, w, &[("cen_rede", true, None, "Rede e Bluetooth", "Sem Bluetooth no PC, o lugar vira Silêncio"), ("cen_som", true, None, "Volume", ""), ("cen_brilho", true, None, "Brilho", ""), ("cen_musica", true, None, "Música", "")]);
        y = self.rotulo(u, x, y, "Atalhos. Clique para pôr ou tirar, eles entram na ordem do clique");
        let l = crate::cartoes::botoes(&self.cfg);
        let (n, v) = (6usize, 10.0);
        let lb = (w - v * (n as f32 - 1.0)) / n as f32;
        for (k, (b, i, nome)) in crate::cartoes::BOTOES.iter().enumerate() {
            let q = r(x + (k % n) as f32 * (lb + v), y + (k / n) as f32 * 88.0, lb, 78.0);
            let (s, c) = u.area(q);
            let on = l.iter().position(|z| z == b);
            u.ret(q, 15.0, if on.is_some() { Cor(acento(), if s { 0.34 } else { 0.24 }) } else { Cor(BR, if s { 0.09 } else { 0.045 }) });
            if let Some(p) = on { u.borda(q, 15.0, Cor(acento(), 0.9), 1.4); u.txt(r(q.x + q.w - 26.0, q.y + 6.0, 18.0, 16.0), &(p + 1).to_string(), 11.0, 700, Cor(acento(), 1.0), Al::D); }
            u.ico_c(q.x + q.w / 2.0, q.y + 31.0, 23.0, *i, Cor(BR, if on.is_some() { 0.97 } else { 0.6 }));
            u.txt(r(q.x + 2.0, q.y + 52.0, q.w - 4.0, 17.0), nome, 11.5, 600, Cor(BR, if on.is_some() { 0.95 } else { 0.6 }), Al::C);
            if c { let mut m = l.clone(); if let Some(p) = on { m.remove(p); } else { m.push(b); } self.cfgp(&[("central_botoes", json!(m))]); }
        }
        y += crate::cartoes::BOTOES.len().div_ceil(n) as f32 * 88.0 + 8.0;
        y = self.rotulo(u, x, y, "Vidro");
        y = self.fracoes(u, x, y, w, &[("central_opac", 55, "Cobertura", "Mais alta fica mais fácil de ler")]);
        if self.cfg.s("vidro_tipo", "fosco") == "lente" { y = self.reguas(u, x, y, w, &[("central_borrao", 16, "Desfoque do fundo", "", 0.0, 40.0, "")]); }
        y
    }
    fn ver_widgets(&mut self, u: &mut Ui, x: f32, y: f32, w: f32) -> f32 {
        let mut y = y;
        // widgets de vidro
        y = self.rotulo(u, x, y, "Widgets de vidro na área de trabalho");
        self.cartao(u, x, y, w, 50.0 * jeitos::WIDGETS.len() as f32);
        for (k, n) in jeitos::WIDGETS.iter().enumerate() {
            let q = r(x, y + 50.0 * k as f32, w, 50.0);
            self.linha(u, q, k, None, n.trim_end_matches(" de vidro"), "", 60.0);
            let on = plugins::ligado(n);
            if u.chave(id(n), x + w - 58.0, q.y + 12.5, on, true) { jeitos::widget(n, !on); }
        }
        y += 50.0 * jeitos::WIDGETS.len() as f32 + 8.0;
        u.txt(r(x + 4.0, y, w - 8.0, 18.0), "Arraste para mudar de lugar. Ctrl com a rodinha muda o tamanho. O X no canto tira da tela.", 11.5, 400, Cor(BR, 0.5), Al::E);
        y += 34.0;
        if u.botao(r(x, y, 130.0, 34.0), "Tirar todos", 0, true) { let n = plugins::tirar_todos(); self.dizer(if n == 0 { "Nenhum widget na tela".into() } else { "Widgets tirados".into() }, true); }
        if u.botao(r(x + 138.0, y, 190.0, 34.0), "Outros widgets e plugins", 0, true) { self.entrar(Plugins); u.clique = false; }
        y + 52.0
    }
    fn jeito_usar(&mut self, i: &str) {
        let ok = jeitos::usar(i);
        self.cfg = barra::Cfg::ler();
        self.vestir();
        self.outra = true;
        if !ok { self.dizer("Não consegui guardar a troca".into(), false); } else if !self.ligada { self.dizer("Guardado. Vale quando a barra estiver ligada".into(), true); } else { self.dizer(format!("Versão {} em uso", jeitos::achar(i).nome), true); }
    }
}
