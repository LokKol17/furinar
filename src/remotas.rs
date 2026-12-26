//! O que o Furinar guarda do servidor de música: as playlists abertas como
//! aba e os dados das faixas, em `furinar_remotas.json` ao lado da
//! configuração. Com isso as abas abrem na hora, com ou sem rede.
//!
//! Uma faixa do servidor é uma chave `subsonic://<codigo>/<id>`, que entra
//! onde entraria o caminho de um arquivo: favoritas, contagens, `.m3u8`.

use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::subsonic::{Faixa, Playlist};
use crate::track::TrackInfo;

const ESQUEMA: &str = "subsonic://";

/// A chave é de uma faixa do servidor, e não o caminho de um arquivo.
pub fn e_remota(chave: &str) -> bool {
    chave.starts_with(ESQUEMA)
}

/// Chave de uma faixa. O id vem do servidor: o que não é letra, número, `-`
/// ou `_` vira `%xx`, para a chave caber numa linha de `.m3u8`, não ganhar
/// extensão e não se confundir com um caminho.
pub fn chave_da_faixa(codigo: &str, id: &str) -> String {
    let mut chave = format!("{ESQUEMA}{codigo}/");
    for b in id.bytes() {
        if b.is_ascii_alphanumeric() || b == b'-' || b == b'_' {
            chave.push(char::from(b));
        } else {
            chave.push_str(&format!("%{b:02X}"));
        }
    }
    chave
}

/// Código do servidor da faixa.
pub fn codigo_da_faixa(chave: &str) -> Option<&str> {
    Some(chave.strip_prefix(ESQUEMA)?.split_once('/')?.0)
}

/// Identidade da aba de uma playlist na config. Nunca é igual à de uma
/// faixa: o id de faixa não tem `/`.
pub fn chave_da_playlist(codigo: &str, id: &str) -> String {
    format!("{ESQUEMA}{codigo}/playlist/{id}")
}

/// Uma playlist do servidor aberta como aba.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Aberta {
    pub codigo: String,
    pub id: String,
    pub nome: String,
    /// Chaves das faixas, na ordem do servidor
    #[serde(default)]
    pub faixas: Vec<String>,
}

#[derive(Default, Serialize, Deserialize)]
pub struct Remotas {
    /// Na ordem das abas
    #[serde(default)]
    playlists: Vec<Aberta>,
    #[serde(default)]
    faixas: HashMap<String, Faixa>,
    #[serde(skip)]
    caminho: Option<PathBuf>,
}

impl Remotas {
    pub fn carregar() -> Self {
        let caminho = crate::config::config_path().with_file_name("furinar_remotas.json");
        let mut r = Self::desde_json(&fs::read_to_string(&caminho).unwrap_or_default());
        r.caminho = Some(caminho);
        r
    }

    fn desde_json(conteudo: &str) -> Self {
        serde_json::from_str(conteudo).unwrap_or_default()
    }

    pub fn salvar(&self) {
        let Some(caminho) = &self.caminho else {
            return;
        };
        if let Ok(json) = serde_json::to_string(self) {
            let temporario = caminho.with_extension("json.tmp");
            if fs::write(&temporario, json).is_ok() {
                let _ = fs::rename(&temporario, caminho);
            }
        }
    }

    /// As playlists abertas do servidor `codigo`.
    pub fn abertas<'a>(&'a self, codigo: &'a str) -> impl Iterator<Item = &'a Aberta> {
        self.playlists.iter().filter(move |p| p.codigo == codigo)
    }

    pub fn aberta(&self, codigo: &str, id: &str) -> Option<&Aberta> {
        self.playlists
            .iter()
            .find(|p| p.codigo == codigo && p.id == id)
    }

    /// Passa a guardar a playlist, ainda sem faixas. Já aberta: nada muda.
    pub fn abrir(&mut self, codigo: &str, id: &str, nome: &str) {
        if self.aberta(codigo, id).is_none() {
            self.playlists.push(Aberta {
                codigo: codigo.to_string(),
                id: id.to_string(),
                nome: nome.to_string(),
                faixas: Vec::new(),
            });
        }
    }

    pub fn fechar(&mut self, codigo: &str, id: &str) {
        self.playlists.retain(|p| p.codigo != codigo || p.id != id);
    }

    /// Troca o que está guardado pelo que o servidor respondeu. `false` se já
    /// era igual, ou se a playlist não está mais aberta.
    pub fn atualizar(&mut self, codigo: &str, nova: Playlist) -> bool {
        let Some(aberta) = self
            .playlists
            .iter_mut()
            .find(|p| p.codigo == codigo && p.id == nova.id)
        else {
            return false;
        };
        let mut mudou = false;
        // Sem nome na resposta: fica o que já se sabia
        if !nova.nome.is_empty() && aberta.nome != nova.nome {
            aberta.nome = nova.nome;
            mudou = true;
        }
        let mut chaves = Vec::with_capacity(nova.faixas.len());
        for faixa in nova.faixas {
            let chave = chave_da_faixa(codigo, &faixa.id);
            if self.faixas.get(&chave) != Some(&faixa) {
                self.faixas.insert(chave.clone(), faixa);
                mudou = true;
            }
            chaves.push(chave);
        }
        if aberta.faixas != chaves {
            aberta.faixas = chaves;
            mudou = true;
        }
        mudou
    }

    /// Os dados de uma faixa como vieram do servidor.
    pub fn origem(&self, chave: &str) -> Option<&Faixa> {
        self.faixas.get(chave)
    }

    /// Id da capa da faixa no servidor. Faixa guardada antes de o Furinar
    /// anotar a capa: o id dela também serve no Navidrome.
    pub fn capa(&self, chave: &str) -> Option<String> {
        let f = self.origem(chave)?;
        Some(f.capa.as_ref().unwrap_or(&f.id).clone())
    }

    /// Os dados de uma faixa, como o resto do app os usa.
    pub fn faixa(&self, chave: &str) -> Option<TrackInfo> {
        let f = self.faixas.get(chave)?;
        Some(TrackInfo {
            path: chave.to_string(),
            titulo: f.titulo.clone(),
            artista: f.artista.clone(),
            album: f.album.clone(),
            numero: f.numero,
            duracao: f.duracao,
            adicionado: f.adicionado,
            ganho: f.ganho,
        })
    }

    /// Esquece os dados das faixas que nenhuma playlist aberta tem e que
    /// ninguém mais usa (`em_uso`: favoritas, contagens, `.m3u8`).
    pub fn limpar(&mut self, em_uso: &HashSet<String>) {
        let abertas: HashSet<&String> = self.playlists.iter().flat_map(|p| &p.faixas).collect();
        self.faixas
            .retain(|chave, _| abertas.contains(chave) || em_uso.contains(chave));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn faixa(id: &str, titulo: &str) -> Faixa {
        Faixa {
            id: id.into(),
            titulo: titulo.into(),
            artista: Some("Banda".into()),
            album: None,
            numero: 1002,
            duracao: 200,
            adicionado: 7,
            ganho: Some(0.5),
            tamanho: 4211,
            sufixo: "opus".into(),
            capa: None,
        }
    }

    fn playlist(nome: &str, faixas: Vec<Faixa>) -> Playlist {
        Playlist {
            id: "p1".into(),
            nome: nome.into(),
            faixas,
        }
    }

    #[test]
    fn chave_cabe_onde_cabe_um_caminho() {
        let k = chave_da_faixa("1a2b3c4d", "7Hx_-9");
        assert_eq!(k, "subsonic://1a2b3c4d/7Hx_-9");
        assert!(e_remota(&k) && !e_remota("/m/a.mp3") && !e_remota("https://x/a.mp3"));
        assert_eq!(codigo_da_faixa(&k), Some("1a2b3c4d"));
        assert_eq!(codigo_da_faixa("/m/a.mp3"), None);
        // Igual vista de uma lista especial (raiz vazia)
        assert_eq!(crate::biblioteca::chave_faixa("".as_ref(), &k), k);
        assert_eq!(crate::biblioteca::chave_caminho(k.as_ref()), k);
        // Nem quebra de linha, nem "..", nem extensão, nem outra pasta
        let feia = chave_da_faixa("1a2b3c4d", "../a\\b\n.mkv é");
        assert_eq!(feia, "subsonic://1a2b3c4d/%2E%2E%2Fa%5Cb%0A%2Emkv%20%C3%A9");
        assert_ne!(chave_da_faixa("c", "a/b"), chave_da_faixa("c", "a%2Fb"));
        assert_ne!(
            chave_da_faixa("c", "playlist/x"),
            chave_da_playlist("c", "x")
        );
    }

    #[test]
    fn abre_atualiza_e_volta_do_disco() {
        let mut r = Remotas::default();
        r.abrir("c", "p1", "Treino");
        assert_eq!(r.aberta("c", "p1").unwrap().faixas.len(), 0);
        let nova = || {
            playlist(
                "Treino",
                vec![faixa("b", "B"), faixa("a", "A"), faixa("b", "B")],
            )
        };
        assert!(r.atualizar("c", nova()));
        assert_eq!(
            r.aberta("c", "p1").unwrap().faixas,
            ["subsonic://c/b", "subsonic://c/a", "subsonic://c/b"]
        );
        // Abrir de novo não zera
        r.abrir("c", "p1", "Treino");
        assert_eq!(r.aberta("c", "p1").unwrap().faixas.len(), 3);

        let r = Remotas::desde_json(&serde_json::to_string(&r).unwrap());
        assert_eq!(r.abertas("c").count(), 1);
        assert_eq!(r.abertas("outro").count(), 0);
        let t = r.faixa("subsonic://c/a").unwrap();
        assert_eq!(
            (t.path.as_str(), t.titulo.as_str()),
            ("subsonic://c/a", "A")
        );
        assert_eq!(t.artista.as_deref(), Some("Banda"));
        assert_eq!((t.numero, t.duracao, t.adicionado), (1002, 200, 7));
        assert_eq!(t.ganho, Some(0.5));
        assert!(r.faixa("subsonic://c/x").is_none());
        // Corrompido: começa vazio em vez de derrubar o app
        assert_eq!(Remotas::desde_json("{lixo").abertas("c").count(), 0);
    }

    /// Só o que mudou de verdade faz a aba ser remontada.
    #[test]
    fn atualizar_diz_se_mudou() {
        let mut r = Remotas::default();
        r.abrir("c", "p1", "Treino");
        assert!(r.atualizar("c", playlist("Treino", vec![faixa("a", "A")])));
        assert!(!r.atualizar("c", playlist("Treino", vec![faixa("a", "A")])));
        // Nome da playlist, título de uma faixa, ordem
        assert!(r.atualizar("c", playlist("Corrida", vec![faixa("a", "A")])));
        assert_eq!(r.aberta("c", "p1").unwrap().nome, "Corrida");
        assert!(r.atualizar("c", playlist("Corrida", vec![faixa("a", "A2")])));
        assert_eq!(r.faixa("subsonic://c/a").unwrap().titulo, "A2");
        // Fechada enquanto a resposta vinha: não volta
        r.fechar("c", "p1");
        assert!(!r.atualizar("c", playlist("Corrida", vec![faixa("a", "A")])));
        assert_eq!(r.abertas("c").count(), 0);
    }

    #[test]
    fn limpar_guarda_o_que_alguem_usa() {
        let mut r = Remotas::default();
        r.abrir("c", "p1", "Treino");
        r.atualizar("c", playlist("T", vec![faixa("a", "A"), faixa("b", "B")]));
        r.limpar(&HashSet::new());
        assert!(r.faixa("subsonic://c/a").is_some());
        r.fechar("c", "p1");
        r.limpar(&HashSet::from(["subsonic://c/b".to_string()]));
        assert!(r.faixa("subsonic://c/a").is_none());
        assert!(r.faixa("subsonic://c/b").is_some());
    }

    /// Gravado num temporário e trocado: não sobra arquivo pela metade.
    #[test]
    fn grava_ao_lado_da_config() {
        let pasta = std::env::temp_dir().join(format!("furinar-remotas-{}", std::process::id()));
        fs::create_dir_all(&pasta).unwrap();
        let mut r = Remotas {
            caminho: Some(pasta.join("furinar_remotas.json")),
            ..Default::default()
        };
        r.abrir("c", "p1", "Treino");
        r.salvar();
        let nomes: Vec<_> = fs::read_dir(&pasta)
            .unwrap()
            .flatten()
            .map(|e| e.file_name())
            .collect();
        assert_eq!(nomes, ["furinar_remotas.json"]);
        let texto = fs::read_to_string(pasta.join("furinar_remotas.json")).unwrap();
        assert_eq!(Remotas::desde_json(&texto).abertas("c").count(), 1);
        fs::remove_dir_all(&pasta).unwrap();
    }
}
