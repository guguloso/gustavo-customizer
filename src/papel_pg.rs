//! Paginas "Descobrir" (busca nos sites) e "Opcoes deste papel" (o que a cena deixa mudar).
use super::*;
use crate::hub::{self, Fonte, Item, FONTES};
use crate::{palco, papel::Tipo};

#[derive(Default)]
pub struct Hub { fonte: usize, ordem: usize, tipo: usize, pag: u32, itens: Vec<Item>, mais: bool, pub buscando: bool, erro: Option<String>, ver: Option<Item>, vez: u32, abriu: bool, sem_we: bool }
pub enum HubMsg { Lista(u32, Result<(Vec<Item>, bool), String>), Mini }

impl App {
    pub fn hub_chegou(&mut self, m: HubMsg) {
        if let HubMsg::Lista(v, r) = m {
            if v != self.hub.vez { return; }
            self.hub.buscando = false;
            match r {
                Ok((l, mais)) => {
                    let l: Vec<Item> = l.into_iter().filter(|i| !self.hub.itens.iter().any(|x| x.fonte == i.fonte && x.id == i.id)).collect();
                    let c = self.cor.clone();
                    hub::minis(&l, move || c.manda(Msg::Hub(HubMsg::Mini)));
                    self.hub.mais = mais && !l.is_empty();
                    self.hub.itens.extend(l);
                }
                Err(e) => self.hub.erro = Some(e),
            }
        }
    }
    fn hub_buscar(&mut self, nova: bool) { self.hub.sem_we = papel::motor_deles().is_none();
        let h = &mut self.hub;
        if nova { h.pag = 0; h.itens.clear(); h.ver = None; self.rol.insert(Descobrir, (0.0, 0.0)); }
        h.pag += 1; h.vez += 1; h.buscando = true; h.erro = None; h.mais = false;
        let (f, t, o, ti, p, v) = (FONTES[h.fonte].0, self.campos.get("hub").cloned().unwrap_or_default(), h.ordem, h.tipo, h.pag, h.vez);
        self.cor.fundo(move |c| c.manda(Msg::Hub(HubMsg::Lista(v, hub::buscar(f, &t, o, ti, p)))));
    }
    pub fn hub_entrar(&mut self) { if !self.hub.abriu { self.hub.abriu = true; std::thread::spawn(hub::faxina); self.hub_buscar(true); } }
    fn hub_pegar(&mut self, i: Item, usar: bool) {
        self.ocupado = Some("Baixando...".into());
        self.cor.fundo(move |c| {
            let ult = std::cell::Cell::new(0);
            let r = hub::baixar(&i, &|a, t| if a / 400_000 != ult.get() { ult.set(a / 400_000); c.manda(Msg::Baixando(if t > 0 { format!("Baixando {}%", a * 100 / t) } else { format!("Baixando {}", gb(a as u64)) })); });
            c.manda(match concluir(c, r, usar) { Ok(s) => Msg::Aviso(s, true), Err(e) => Msg::Aviso(format!("Não deu: {e}"), false) });
        });
    }
    pub fn p_hub(&mut self, u: &mut Ui, x: f32, y: f32, w: f32) -> f32 {
        if let Some(i) = self.hub.ver.clone() { return self.p_hub_item(u, x, y, w, i); }
        let mut y = self.titulo(u, x, y, w, "Descobrir", "Papéis de parede de vários sites, foto ou animado. Clique num para ver maior e usar.");
        let mut t = self.campos.get("hub").cloned().unwrap_or_default();
        let e = u.campo(id("hub"), r(x, y, w - 110.0, 38.0), &mut t, "Procurar: anime, carro, espaço, samurai...", Some(ic::LUPA));
        self.campos.insert("hub", t);
        if u.botao(r(x + w - 100.0, y + 2.0, 100.0, 34.0), "Procurar", 1, !self.hub.buscando) || e == Some(true) { self.hub_buscar(true); }
        y += 50.0;
        // fontes
        let (mut cx, h) = (x, 30.0);
        for (k, (_, n)) in FONTES.iter().enumerate() {
            let l = u.larg(n, 12.0, 600) + 26.0;
            if cx + l > x + w { cx = x; y += h + 8.0; }
            let q = r(cx, y, l, h);
            let (s, c) = u.area(q);
            let sel = self.hub.fonte == k;
            let v = u.mola(id(n) ^ 0x31, s as u8 as f32, 420.0, 34.0);
            u.ret(q, 15.0, if sel { Cor(acento(), 1.0) } else { Cor(BR, 0.07 + 0.05 * v) });
            u.txt(q, n, 12.0, 600, if sel { Cor(if luz(acento()) > 0.7 { 1 } else { 0xfffffe }, 1.0) } else { Cor(BR, 0.8) }, Al::C);
            if c && !sel { self.hub.fonte = k; self.hub_buscar(true); }
            cx += l + 8.0;
        }
        y += h + 14.0;
        let f = FONTES[self.hub.fonte].0;
        let (mut dir, linha) = (x + w, hub::tem_tipo(f) || hub::tem_ordem(f));
        if hub::tem_tipo(f) && f != Fonte::Oficina { const O: [&str; 3] = ["Todos", "Animados", "Fotos"]; if let Some(k) = u.seg(id("hub_tipo"), dir, y, &O, self.hub.tipo) { self.hub.tipo = k; self.hub_buscar(true); } dir -= O.iter().map(|a| u.larg(a, 12.0, 500) + 24.0).sum::<f32>() + 14.0; }
        if hub::tem_ordem(f) { const O: [&str; 4] = ["Em alta", "Novos", "Populares", "Sorteio"]; let o = if f == Fonte::Oficina { &O[..3] } else { &O[..] }; if let Some(k) = u.seg(id("hub_ordem"), dir, y, o, self.hub.ordem.min(o.len() - 1)) { self.hub.ordem = k; self.hub_buscar(true); } }
        if linha { u.txt(r(x + 4.0, y, 240.0, 28.0), &if self.hub.itens.is_empty() { String::new() } else { format!("{} papéis", self.hub.itens.len()) }, 12.0, 600, Cor(BR, 0.5), Al::E); y += 42.0; }
        if hub::precisa_chave(f) && hub::chave(f).is_empty() {
            self.cartao(u, x, y, w, 128.0);
            u.txt(r(x + 16.0, y + 14.0, w - 32.0, 20.0), &format!("O {} pede uma chave gratuita", hub::nome(f)), 14.0, 600, Cor(BR, 0.95), Al::E);
            u.txt(r(x + 16.0, y + 36.0, w - 32.0, 20.0), "Crie a conta no site, copie a chave e cole aqui. Ela fica só neste PC.", 12.5, 400, Cor(BR, 0.6), Al::E);
            let mut k = self.campos.get("hub_chave").cloned().unwrap_or_default();
            u.campo(id("hub_chave"), r(x + 16.0, y + 74.0, w - 270.0, 36.0), &mut k, "Chave", None);
            if u.botao(r(x + w - 244.0, y + 75.0, 110.0, 34.0), "Abrir o site", 0, true) { crate::acoes::abrir(hub::site_da_chave(f), ""); }
            if u.botao(r(x + w - 124.0, y + 75.0, 108.0, 34.0), "Guardar", 1, k.trim().len() > 10) { hub::por_chave(f, &k); k.clear(); self.hub_buscar(true); }
            self.campos.insert("hub_chave", k);
            return y + 128.0;
        }
        if f == Fonte::Oficina && self.hub.sem_we {
            let quem = crate::oficina::usuario();
            self.cartao(u, x, y, w, 128.0);
            u.txt(r(x + 16.0, y + 14.0, w - 32.0, 20.0), &if quem.is_empty() { "Sua conta tem o Wallpaper Engine? Baixe daqui sem instalar ele".to_string() } else { format!("Baixando com a conta {quem}") }, 14.0, 600, Cor(BR, 0.95), Al::E);
            u.txt(r(x + 16.0, y + 36.0, w - 32.0, 20.0), if quem.is_empty() { "Digite só o usuário. A senha vai na janela da SteamCMD. Conta sem ele, a Steam nega." } else { "Na primeira vez a janela da SteamCMD pede a senha. Depois é só clicar em Usar." }, 12.5, 400, Cor(BR, 0.6), Al::E);
            if quem.is_empty() {
                let mut k = self.campos.get("hub_conta").cloned().unwrap_or_default();
                let e = u.campo(id("hub_conta"), r(x + 16.0, y + 74.0, w - 292.0, 36.0), &mut k, "Usuário da Steam", None);
                if (u.botao(r(x + w - 266.0, y + 75.0, 108.0, 34.0), "Usar esta", 1, k.trim().len() >= 3) || e == Some(true)) && k.trim().len() >= 3 { if crate::oficina::por_usuario(&k) { k.clear(); } else { self.cor.manda(Msg::Aviso("Use o nome de usuário, com letras, números e _".into(), false)); } }
                self.campos.insert("hub_conta", k);
            } else if u.botao(r(x + 16.0, y + 75.0, 130.0, 34.0), "Trocar de conta", 0, self.ocupado.is_none()) { crate::oficina::por_usuario(""); }
            if u.botao(r(x + w - 148.0, y + 75.0, 132.0, 34.0), "Abrir uma cena", 0, self.ocupado.is_none()) { if let Some(a) = super::escolher(false) { self.trazer(a); } }
            y += 142.0;
        }
        let q = (w - 24.0) / 3.0;
        let a = q * 9.0 / 16.0;
        u.carga = 2;
        let (mut toque, mut usar) = (None, None);
        let n = self.hub.itens.len();
        for (k, i) in self.hub.itens.iter().enumerate() {
            let c = r(x + (k % 3) as f32 * (q + 12.0), y + (k / 3) as f32 * (a + 38.0), q, a);
            if c.y > 1700.0 || c.y + a + 38.0 < 0.0 { continue; }
            let (s, cl) = u.area(c);
            let v = u.mola(id(&i.mini), s as u8 as f32, 420.0, 30.0);
            let c2 = c.dentro(-2.0 * v);
            let m = hub::mini(i);
            if !m.exists() || !u.foto(&m.to_string_lossy(), c2, 11.0) { u.ret(c2, 11.0, Cor(CARTAO, 1.0)); u.ico(c.x + q / 2.0, c.y + a / 2.0, 22.0, ic::IMAGEM, Cor(BR, 0.2)); }
            if i.tipo != Tipo::Imagem { u.bola(c.x + q - 17.0, c.y + 17.0, 10.0, Cor(0, 0.6)); u.ico(c.x + q - 16.5, c.y + 17.0, 10.0, ic::PLAY, Cor(0xfffffe, 0.95)); }
            u.txt(r(c.x + 2.0, c.y + a + 6.0, q - 100.0, 18.0), &i.nome, 12.0, 500, Cor(BR, 0.85), Al::E);
            u.txt(r(c.x + q - 100.0, c.y + a + 6.0, 98.0, 18.0), if self.hub.fonte == 0 { hub::nome(i.fonte) } else { i.info.split(',').next().unwrap_or("") }, 11.0, 400, Cor(BR, 0.45), Al::D);
            // atalho no proprio cartao: baixa e coloca sem abrir a pagina
            let b = r(c.x + q - 74.0, c.y + a - 38.0, 66.0, 30.0);
            let bs = v > 0.05 && self.ocupado.is_none() && b.tem(u.mouse);
            if v > 0.05 && self.ocupado.is_none() { u.ret(b, 15.0, Cor(if bs { acento() } else { 0x101013 }, (if bs { 1.0 } else { 0.78 }) * v)); u.borda(b, 15.0, Cor(0xffffff, 0.16 * v), 1.0); u.txt(b, "Usar", 12.5, 600, Cor(0xffffff, 0.97 * v), Al::C); }
            if cl { if bs { usar = Some(i.clone()); } else { toque = Some(i.clone()); } }
        }
        if let Some(i) = usar { self.hub_pegar(i, true); }
        if let Some(i) = toque { self.hub.ver = Some(i); self.outra = true; }
        y += n.div_ceil(3) as f32 * (a + 38.0);
        if self.hub.buscando { u.txt(r(x, y, w, 60.0), "Procurando...", 13.0, 500, Cor(BR, 0.55), Al::C); return y + 60.0; }
        if let Some(e) = self.hub.erro.clone() {
            self.cartao(u, x, y, w, 64.0);
            u.txt(r(x + 16.0, y, w - 150.0, 64.0), &format!("Não consegui procurar: {e}"), 13.0, 500, Cor(BR, 0.75), Al::E);
            if u.botao(r(x + w - 126.0, y + 15.0, 110.0, 34.0), "Tentar de novo", 0, true) { self.hub.pag = self.hub.pag.saturating_sub(1); self.hub_buscar(n == 0); }
            return y + 74.0;
        }
        if n == 0 { u.txt(r(x, y, w, 60.0), "Nada com esse nome aqui. Em inglês costuma aparecer mais coisa", 13.0, 500, Cor(BR, 0.55), Al::C); return y + 60.0; }
        if self.hub.mais { if u.botao(r(x + w / 2.0 - 70.0, y + 4.0, 140.0, 36.0), "Mostrar mais", 0, true) { self.hub_buscar(false); } y += 48.0; }
        y
    }
    fn p_hub_item(&mut self, u: &mut Ui, x: f32, y: f32, w: f32, i: Item) -> f32 {
        if u.botao(r(x, y + 6.0, 90.0, 32.0), "Voltar", 0, true) { self.hub.ver = None; self.outra = true; }
        let mut y = y + 52.0;
        let a = w * 9.0 / 16.0;
        let q = r(x, y, w, a);
        let m = hub::mini(&i);
        u.carga = 1;
        if !m.exists() || !u.foto(&m.to_string_lossy(), q, 16.0) { u.ret(q, 16.0, Cor(CARTAO, 1.0)); }
        u.borda(q, 16.0, Cor(BR, 0.08), 1.0);
        y += a + 16.0;
        u.txt(r(x, y, w, 28.0), &i.nome, 19.0, 700, Cor(BR, 1.0), Al::E);
        u.txt(r(x, y + 28.0, w, 20.0), &format!("{} · {}", hub::nome(i.fonte), i.info), 12.5, 400, Cor(BR, 0.55), Al::E);
        y += 62.0;
        let livre = self.ocupado.is_none();
        let st = i.fonte == Fonte::Oficina;
        if u.botao(r(x, y, 190.0, 38.0), "Usar como papel de parede", 1, livre) { self.hub_pegar(i.clone(), true); }
        if u.botao(r(x + 200.0, y, 110.0, 38.0), "Só baixar", 0, livre) { self.hub_pegar(i.clone(), false); }
        if u.botao(r(x + 320.0, y, 130.0, 38.0), "Abrir a página", 0, true) { crate::acoes::abrir(&i.site, ""); }
        y += 50.0;
        if st { y += u.par(x, y, w * 0.8, "A sua Steam baixa por trás e o papel entra sozinho. Ele também aparece nas suas inscrições da oficina.", 12.5, 400, Cor(BR, 0.5)); }
        y
    }

    // opcoes do papel em uso ------------------------------------------
    fn em_uso(&self) -> Option<(String, Vec<(String, Value)>)> {
        let d = std::path::Path::new(&self.usando).parent()?.to_path_buf();
        if !self.usando.ends_with("project.json") { return None; }
        let j: Value = serde_json::from_str(std::fs::read_to_string(&self.usando).ok()?.trim_start_matches('\u{feff}')).ok()?;
        let mut v: Vec<(String, Value)> = j["general"]["properties"].as_object()?.iter().map(|(k, v)| (k.clone(), v.clone())).collect();
        v.sort_by_key(|(_, v)| v["order"].as_i64().or(v["index"].as_i64()).unwrap_or(0));
        Some((d.file_name()?.to_string_lossy().into(), v))
    }
    pub fn tem_opcoes(&self) -> bool { matches!(papel::estado()["tipo"].as_str(), Some("cena" | "pagina")) && self.em_uso().is_some_and(|x| !x.1.is_empty()) }
    pub fn p_opcoes(&mut self, u: &mut Ui, x: f32, y: f32, w: f32) -> f32 {
        if u.botao(r(x, y, 90.0, 32.0), "Voltar", 0, true) { self.aba = 0; }
        let Some((i, l)) = self.em_uso() else { return y + 40.0 };
        let minhas = palco::props(&i);
        if u.botao(r(x + w - 170.0, y, 170.0, 32.0), "Voltar ao original", 0, minhas.as_object().is_some_and(|o| !o.is_empty())) { palco::por_prop(&i, "", Value::Null); }
        let mut y = y + 48.0;
        let val = |n: &str| if minhas[n].is_null() { l.iter().find(|x| x.0 == n).map_or(Value::Null, |x| x.1["value"].clone()) } else { minhas[n].clone() };
        let l: Vec<_> = l.iter().filter(|(_, p)| p["condition"].as_str().is_none_or(|c| vale(c, &val))).cloned().collect();
        for (k, p) in l {
            let v = if minhas[&k].is_null() { p["value"].clone() } else { minhas[&k].clone() };
            let n = rotular(p["text"].as_str().unwrap_or(&k), &k);
            let q = r(x, y, w, 54.0);
            match p["type"].as_str().unwrap_or("") {
                "bool" => { self.cartao(u, x, y, w, 54.0); self.linha(u, q, 0, None, &n, "", 60.0); let on = v == true; if u.chave(id(&k) ^ 0x91, x + w - 58.0, y + 14.5, on, true) { palco::por_prop(&i, &k, json!(!on)); } }
                "slider" => {
                    self.cartao(u, x, y, w, 54.0); self.linha(u, q, 0, None, &n, "", 330.0);
                    let (a, b) = (p["min"].as_f64().unwrap_or(0.0) as f32, p["max"].as_f64().unwrap_or(1.0) as f32);
                    let c = v.as_f64().or_else(|| v.as_str().and_then(|s| s.parse().ok())).unwrap_or(0.0) as f32;
                    let pa = p["step"].as_f64().unwrap_or(if b - a > 20.0 { 1.0 } else { 0.01 }).max(0.0001) as f32;
                    u.txt(r(x + w - 74.0, y, 60.0, 54.0), &if pa >= 1.0 { format!("{c:.0}") } else { format!("{c:.2}").replace('.', ",") }, 12.0, 500, Cor(BR, 0.6), Al::D);
                    if let Some(m) = u.regua(id(&k) ^ 0x92, x + w - 284.0, y + 27.0, 200.0, c.clamp(a, b), a, b) { let m = (m / pa).round() * pa; if (m - c).abs() > pa * 0.4 { palco::por_prop(&i, &k, json!((m as f64 * 10000.0).round() / 10000.0)); } }
                }
                "color" => {
                    self.cartao(u, x, y, w, 54.0); self.linha(u, q, 0, None, &n, "", 160.0);
                    let c = crate::shader::nums(&v);
                    let h = c.iter().take(3).fold(0u32, |h, x| h << 8 | (x.clamp(0.0, 1.0) * 255.0).round() as u32);
                    u.fixo = true; u.bola(x + w - 136.0, y + 27.0, 11.0, Cor(h, 1.0)); u.fixo = false; u.borda(r(x + w - 148.0, y + 15.0, 24.0, 24.0), 12.0, Cor(BR, 0.25), 1.0);
                    if u.botao(r(x + w - 112.0, y + 12.0, 98.0, 30.0), "Trocar", 0, true) { self.pedir_cor(&format!("{i}|{k}"), h); }
                    if let Some(c) = self.cor_nova(&format!("{i}|{k}")) { let f = |s: u32| (c >> s & 255) as f32 / 255.0; palco::por_prop(&i, &k, json!(format!("{:.4} {:.4} {:.4}", f(16), f(8), f(0)))); }
                }
                "combo" => {
                    let o: Vec<(String, Value)> = p["options"].as_array().into_iter().flatten().map(|o| (rotular(o["label"].as_str().unwrap_or(""), ""), o["value"].clone())).collect();
                    let at = o.iter().position(|o| o.1 == v || super::papel_pg::igual(&o.1, &v)).unwrap_or(0);
                    let l = o.iter().map(|o| u.larg(&o.0, 12.0, 500) + 24.0).sum::<f32>();
                    self.cartao(u, x, y, w, 54.0);
                    if l < w * 0.6 { self.linha(u, q, 0, None, &n, "", l + 20.0); let s: Vec<&str> = o.iter().map(|o| o.0.as_str()).collect(); if let Some(m) = u.seg(id(&k) ^ 0x93, x + w - 14.0, y + 13.0, &s, at) { palco::por_prop(&i, &k, o[m].1.clone()); } }
                    else { self.linha(u, q, 0, None, &n, "", 330.0); if u.botao(r(x + w - 314.0, y + 11.0, 300.0, 32.0), &o.get(at).map_or(String::new(), |o| o.0.clone()), 0, true) && !o.is_empty() { palco::por_prop(&i, &k, o[(at + 1) % o.len()].1.clone()); } }
                }
                "textinput" => {
                    self.cartao(u, x, y, w, 54.0); self.linha(u, q, 0, None, &n, "", w * 0.55);
                    let mut s = v.as_str().unwrap_or("").to_string(); let a = s.clone();
                    u.campo(id(&k) ^ 0x94, r(x + w * 0.45, y + 10.0, w * 0.55 - 14.0, 34.0), &mut s, "", None);
                    if s != a { palco::por_prop(&i, &k, json!(s)); }
                }
                "text" | "group" => { if !n.is_empty() && n != rotular("", &k) { let h = u.par(x + 4.0, y + 6.0, w - 8.0, &n, 12.0, 600, Cor(BR, 0.55)); y += h + 14.0; } continue; }
                _ => continue,
            }
            y += 60.0;
        }
        y
    }
}
pub fn igual(a: &Value, b: &Value) -> bool { let t = |v: &Value| v.as_str().map(|s| s.to_string()).unwrap_or(v.to_string()); t(a) == t(b) }
/// Condicao que o autor pos na opcao, como `relogio.value == 2 && cor.value`. O que nao der para entender vale.
fn vale(c: &str, v: &dyn Fn(&str) -> Value) -> bool {
    let mut t: Vec<String> = vec![];
    let cs: Vec<char> = c.chars().collect();
    let mut i = 0;
    while i < cs.len() {
        let a = cs[i];
        if a.is_whitespace() { i += 1; continue; }
        let ini = i;
        if a == '"' || a == '\'' { i += 1; while i < cs.len() && cs[i] != a { i += 1; } t.push(format!("'{}", cs[ini + 1..i].iter().collect::<String>())); i += 1; continue; }
        if a.is_alphanumeric() || a == '_' || a == '.' || a == '-' { while i < cs.len() && (cs[i].is_alphanumeric() || "_.-".contains(cs[i])) { i += 1; } }
        else { while i < cs.len() && "=!<>&|".contains(cs[i]) && !(i > ini && cs[i] == '!') { i += 1; } if i == ini { i += 1; } }
        t.push(cs[ini..i].iter().collect());
    }
    struct L<'a> { t: Vec<String>, p: usize, v: &'a dyn Fn(&str) -> Value }
    fn sim(v: &Value) -> bool { match v { Value::Bool(b) => *b, Value::Number(n) => n.as_f64() != Some(0.0), Value::String(s) => !s.is_empty() && s != "0" && s != "false", _ => false } }
    fn n(v: &Value) -> Option<f64> { match v { Value::Bool(b) => Some(*b as u8 as f64), Value::Number(n) => n.as_f64(), Value::String(s) => s.trim().parse().ok(), _ => None } }
    impl L<'_> {
        fn come(&mut self, s: &str) -> bool { if self.t.get(self.p).is_some_and(|x| x == s) { self.p += 1; true } else { false } }
        fn ou(&mut self) -> Option<Value> { let mut a = self.e()?; while self.come("||") { let b = self.e()?; a = json!(sim(&a) || sim(&b)); } Some(a) }
        fn e(&mut self) -> Option<Value> { let mut a = self.igual()?; while self.come("&&") { let b = self.igual()?; a = json!(sim(&a) && sim(&b)); } Some(a) }
        fn igual(&mut self) -> Option<Value> {
            let a = self.um()?;
            let Some(o) = self.t.get(self.p).filter(|o| ["==", "===", "!=", "!==", "<", ">", "<=", ">="].contains(&o.as_str())).cloned() else { return Some(a) };
            self.p += 1;
            let b = self.um()?;
            let ig = match (n(&a), n(&b)) { (Some(x), Some(y)) => x == y, _ => igual(&a, &b) };
            let (x, y) = (n(&a).unwrap_or(f64::NAN), n(&b).unwrap_or(f64::NAN));
            Some(json!(match o.as_str() { "==" | "===" => ig, "!=" | "!==" => !ig, "<" => x < y, ">" => x > y, "<=" => x <= y, _ => x >= y }))
        }
        fn um(&mut self) -> Option<Value> {
            if self.come("!") { return self.um().map(|v| json!(!sim(&v))); }
            if self.come("(") { let v = self.ou()?; return self.come(")").then_some(v); }
            let t = self.t.get(self.p)?.clone(); self.p += 1;
            if let Some(s) = t.strip_prefix('\'') { return Some(json!(s)); }
            if let Ok(x) = t.parse::<f64>() { return Some(json!(x)); }
            match t.as_str() { "true" => return Some(json!(true)), "false" => return Some(json!(false)), _ => {} }
            t.strip_suffix(".value").map(|k| (self.v)(k))
        }
    }
    let mut l = L { t, p: 0, v };
    match l.ou() { Some(x) if l.p == l.t.len() => sim(&x), _ => true }
}
/// "雾气/fog" vira "fog": em rotulo de duas linguas, fica a que se le aqui.
fn lingua(o: &str) -> String {
    let latina = |s: &str| s.chars().any(|c| c.is_alphabetic()) && s.chars().all(|c| (c as u32) < 0x370 || (0x2000..0x2100).contains(&(c as u32)));
    if latina(o) { return o.into(); }
    let v: Vec<&str> = o.split(['/', '|', '／', '丨']).map(|s| s.trim()).filter(|s| latina(s)).collect();
    if v.is_empty() { o.into() } else { v.join(" / ") }
}
/// Nomes que quase todo autor usa, em portugues; o resto fica como veio, com a primeira letra maiuscula.
fn traduz(o: &str) -> String {
    const D: &[(&str, &str)] = &[("fog", "Névoa"), ("rain", "Chuva"), ("snow", "Neve"), ("petal", "Pétalas"), ("petals", "Pétalas"), ("leaves", "Folhas"), ("particle", "Partículas"), ("particles", "Partículas"), ("highlight", "Brilho"), ("bloom", "Brilho"), ("clock", "Relógio"), ("time", "Hora"), ("date", "Data"), ("music", "Música"), ("volume", "Volume"), ("opacity", "Opacidade"), ("size", "Tamanho"), ("color", "Cor"), ("colour", "Cor"), ("speed", "Velocidade"), ("camera shake", "Tremor da câmera"), ("shake", "Tremor"), ("camera parallax", "Profundidade com o mouse"), ("mouse parallax", "Profundidade com o mouse"), ("parallax", "Profundidade com o mouse"), ("pointer", "Ponteiro"), ("cursor", "Ponteiro"), ("trail", "Rastro"), ("trail color", "Cor do rastro"), ("trail colour", "Cor do rastro"), ("trail size", "Tamanho do rastro"), ("mouse setting", "Mouse"), ("mouse settings", "Mouse"), ("time module", "Relógio"), ("audio visualizer", "Barras de som"), ("visualizer", "Barras de som"), ("audio bars", "Barras de som"), ("audio response", "Reagir ao som"), ("audio responsive", "Reagir ao som"), ("background", "Fundo"), ("light", "Luz"), ("lights", "Luzes"), ("sun rays", "Raios de sol"), ("sunrays", "Raios de sol"), ("god rays", "Raios de luz"), ("smoke", "Fumaça"), ("fire", "Fogo"), ("stars", "Estrelas"), ("clouds", "Nuvens"), ("water", "Água"), ("wind", "Vento"), ("hair", "Cabelo"), ("eyes", "Olhos"), ("head movement", "Mexer a cabeça"), ("none", "Nenhum"), ("off", "Desligado"), ("on", "Ligado"), ("position", "Posição"), ("scale", "Escala"), ("blur", "Desfoque"), ("brightness", "Claridade"), ("contrast", "Contraste"), ("saturation", "Saturação"), ("fireflies", "Vaga-lumes"), ("dust", "Poeira"), ("text", "Texto"), ("font", "Fonte"), ("24 hour format", "Relógio de 24 horas"), ("24h format", "Relógio de 24 horas"), ("show date", "Mostrar a data"), ("show clock", "Mostrar o relógio"), ("show seconds", "Mostrar os segundos")];
    let b = o.trim().trim_end_matches(':').to_lowercase();
    if let Some(x) = D.iter().find(|x| x.0 == b) { return x.1.into(); }
    let mut c = o.chars();
    c.next().map_or(String::new(), |a| a.to_uppercase().collect::<String>() + c.as_str())
}
fn rotular(s: &str, k: &str) -> String { traduz(&rotulo(s, k)) }
fn rotulo(s: &str, k: &str) -> String {
    let mut o = String::new();
    let mut d = false;
    for c in s.chars() { match c { '<' => { d = true; if !o.ends_with(' ') { o.push(' '); } } '>' => d = false, c if !d => o.push(c), _ => {} } }
    let o = o.replace("&nbsp;", " ").replace("&amp;", "&").split_whitespace().collect::<Vec<_>>().join(" ");
    let o = lingua(&o);
    match o.as_str() { "ui_browse_properties_scheme_color" => "Cor do tema".into(), "" => k.replace('_', " "), o if o.starts_with("ui_") => o.trim_start_matches("ui_editor_properties_").trim_start_matches("ui_browse_properties_").replace('_', " "), o => o.into() }
}
/// Depois de baixar: coloca no papel de parede ou so avisa.
pub fn concluir(c: &Correio, r: Result<papel::Pedido, String>, usar: bool) -> Result<String, String> {
    let p = match r? {
        papel::Pedido::Pronto(p) => p,
        papel::Pedido::Steam(i) => match crate::oficina::pegar(&i, &|s| c.manda(Msg::Baixando(s))) {
            Ok(d) => papel::projeto(&d).ok_or("a Steam baixou, mas esse tipo de papel eu não abro")?,
            Err(e) if e.contains("não tem o Wallpaper") || papel::motor_deles().is_none() => return Err(e),
            Err(_) => { crate::oficina::pagina(&i); c.manda(Msg::Baixando("A Steam não respondeu direto. Clique em Inscrever-se que eu coloco".into())); papel::esperar_steam(&i).ok_or("a Steam não baixou. Tente de novo")? }
        }
    };
    if !usar { return Ok(format!("{} está nos seus papéis", p.nome)); }
    papel::aplicar(&p).map_err(|e| format!("baixou, mas {e}"))?;
    Ok(format!("{} no papel de parede", p.nome))
}
