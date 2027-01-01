//! Programmes de la bibliothèque : lecture, lancement, description, projets
//! GitHub, pilote `biblio-memoire`.

use crate::i18n::tr;
use crate::{art, programmes, projets_github, reconnus, trf, v1, MachineApple1, BASIC_CHAUD};
use apple1_core::program::Program;
use apple1_core::{asm6502, intbasic, program};
use rdk_pilotes::pilotes::biblio_memoire::BiblioMemoire;
use rdk_pilotes::pilotes::editeur_machine::EditeurMachine;
use rdk_pilotes::pilotes::editeur_memoire::EditeurMemoire;
use rdk_pilotes::{formats, Adresse, DocumentEditeur, Langage, Programme, Resultat};
use std::path::{Path, PathBuf};

/// Ligne de description d'un programme de la bibliothèque (v1.0,
/// `library::describe`) : « Source BASIC · 47 lignes · lancer : RUN »,
/// « Woz Monitor (texte hexa) · 0300.031E · lancer : 300R »…
pub fn description_programme(programme: &Programme) -> Option<String> {
    let chemin = programme
        .chemin
        .clone()
        .unwrap_or_else(|| PathBuf::from(&programme.nom));
    let ext = chemin
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    let texte = || String::from_utf8_lossy(&programme.octets).into_owned();
    match Langage::depuis_extension(&ext) {
        Langage::Basic => {
            let n = texte().lines().filter(|l| !l.trim().is_empty()).count();
            return Some(trf!("Source BASIC · {0} lignes · lancer : RUN", n));
        }
        Langage::Assembleur => {
            return Some(match asm6502::assemble_text(&texte(), Some(&chemin), &[]) {
                Ok(a) if !a.bytes.is_empty() => trf!(
                    "Source assembleur 6502 · {0}.{1} · lancer : {2}",
                    format!("{:04X}", a.origin),
                    format!("{:04X}", a.end()),
                    a.run_command()
                ),
                Ok(_) => tr("Source assembleur 6502 · vide").to_string(),
                Err(e) => trf!("Source assembleur 6502 · {0} erreur(s)", e.len()),
            });
        }
        _ => {}
    }
    if ext == "inc" {
        let n = texte().lines().filter(|l| !l.trim().is_empty()).count();
        return Some(trf!(
            "Fichier d'inclusion assembleur · {0} lignes · s'ouvre dans l'éditeur",
            n
        ));
    }
    if MachineApple1::est_art(programme, &chemin) {
        let n = texte().lines().filter(|l| !l.trim().is_empty()).count();
        return Some(trf!(
            "Art ASCII · {0} lignes · ▶ l'affiche (300R) · 🎨 ASCII pour le modifier",
            n
        ));
    }
    let kind = program::kind_of(&chemin, Some(&programme.octets));
    if kind == program::Kind::Wav {
        let duree = apple1_core::wav::parse_audio(&programme.octets)
            .ok()
            .map(|a| a.best_channel().len() as f64 / a.sample_rate.max(1) as f64);
        return Some(match duree {
            Some(d) => trf!(
                "Cassette ACI · {0} s · ▶ la lit et la lance",
                format!("{d:.1}")
            ),
            None => tr("Cassette ACI").to_string(),
        });
    }
    let nature = match kind {
        program::Kind::Hex => tr("Woz Monitor (texte hexa)"),
        program::Kind::Prg => tr("Programme .prg"),
        program::Kind::Bin => return Some(trf!("Binaire · {0} octets", programme.octets.len())),
        _ => tr("Programme"),
    };
    match program::load_bytes(&programme.octets, kind, None) {
        Ok(p) => {
            let plages: Vec<String> = p
                .ranges()
                .iter()
                .map(|(a, b)| format!("{a:04X}.{b:04X}"))
                .collect();
            let lancer = p
                .run
                .or_else(|| p.blocks.first().map(|b| b.0))
                .map(|a| trf!(" · lancer : {0}R", format!("{a:X}")))
                .unwrap_or_default();
            Some(format!("{nature} · {}{lancer}", plages.join(" ")))
        }
        Err(e) => Some(format!("{nature} · {e}")),
    }
}

impl MachineApple1 {
    pub(crate) fn est_basic(p: &Program) -> bool {
        p.blocks.iter().any(|b| b.0 == intbasic::ZP_START)
    }

    /// Art ASCII de la v1.0 : dessin `.txt` ou photo, en programme 6502 (`300R`).
    fn programme_art(&mut self, programme: &Programme, chemin: &Path) -> Resultat<Option<Program>> {
        let titre = chemin
            .file_stem()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_default();
        let dessin = if art::est_image(&programme.nom) {
            art::depuis_image(&programme.octets)
                .map_err(|e| self.erreur(trf!("{0} : {1}", programme.nom, e)))?
        } else if Self::est_art(programme, chemin) {
            apple1_core::asciiart::Art::from_text(&String::from_utf8_lossy(&programme.octets))
        } else {
            return Ok(None);
        };
        let a = asm6502::assemble_text(&art::source(&dessin, &titre), None, &[]).map_err(|e| {
            self.erreur(trf!(
                "art ASCII : {0}",
                e.first().map(|x| x.to_string()).unwrap_or_default()
            ))
        })?;
        Ok(Some(Program {
            blocks: vec![(a.origin, a.bytes)],
            run: Some(a.origin),
            notes: vec![tr("art ASCII").into()],
        }))
    }

    /// Le texte se lit comme un vidage du Woz Monitor (`0300: A9 01…`).
    fn est_vidage_woz(programme: &Programme) -> bool {
        program::load_bytes(&programme.octets, program::Kind::Hex, None)
            .map(|p| !p.blocks.is_empty())
            .unwrap_or(false)
    }

    /// Un `.txt` de dessin (et pas un vidage du Woz Monitor).
    fn est_art(programme: &Programme, chemin: &Path) -> bool {
        let txt = chemin
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| e.eq_ignore_ascii_case("txt"))
            .unwrap_or(false);
        txt && !Self::est_vidage_woz(programme)
            && std::str::from_utf8(&programme.octets)
                .map(|t| art::ressemble_art(t, chemin))
                .unwrap_or(false)
    }

    pub(crate) fn programme_de(&mut self, programme: &Programme) -> Resultat<Program> {
        let chemin = programme
            .chemin
            .clone()
            .unwrap_or_else(|| PathBuf::from(&programme.nom));
        if let Some(p) = self.programme_art(programme, &chemin)? {
            self.plan = None;
            return Ok(p);
        }
        // v1.0 : réglages enregistrés (⚙, programs.json du dossier)
        self.plan = None;
        if let Some(reglages) = programmes::enregistres(&chemin) {
            let plan = programmes::plan(&chemin, &reglages, programme.octets.len())
                .map_err(|e| self.erreur(e))?;
            let mut p = programmes::construire(&chemin, &programme.octets, &plan)
                .map_err(|e| self.erreur(trf!("{0} : {1}", programme.nom, e)))?;
            p.notes.push(tr("réglages de programs.json").into());
            self.plan = Some(plan);
            return Ok(p);
        }
        // binaire brut sans réglages : en $0300, comme la v1.0 (`params::from_file`)
        if program::kind_of(&chemin, Some(&programme.octets)) == program::Kind::Bin {
            let fin = (0x300 + programme.octets.len().max(1) - 1).min(0xFFFF);
            let reglages = v1::params::ProgParams {
                load_addr: "300".into(),
                ranges: format!("300.{fin:X}"),
                run_addr: "300".into(),
                run_cmd: "300R".into(),
                ..Default::default()
            };
            let plan = programmes::plan(&chemin, &reglages, programme.octets.len())
                .map_err(|e| self.erreur(e))?;
            let p = programmes::construire(&chemin, &programme.octets, &plan)
                .map_err(|e| self.erreur(trf!("{0} : {1}", programme.nom, e)))?;
            self.plan = Some(plan);
            return Ok(p);
        }
        let nom = chemin
            .file_name()
            .map(|n| n.to_string_lossy().to_lowercase())
            .unwrap_or_default();
        // le BASIC de l'utilisateur, posé dans la bibliothèque
        if programme.octets.len() == 4096 && programme.octets[0] == 0x4C && nom.contains("basic") {
            return Ok(Program {
                blocks: vec![(0xE000, programme.octets.clone())],
                run: Some(0xE000),
                notes: vec![],
            });
        }
        if nom.ends_with(".prg") {
            if programme.octets.len() < 3 {
                return Err(self.erreur(tr("fichier .prg trop court")));
            }
            let a = u16::from_le_bytes([programme.octets[0], programme.octets[1]]);
            return Ok(Program {
                blocks: vec![(a, programme.octets[2..].to_vec())],
                run: Some(a),
                notes: vec![],
            });
        }
        // 0.1.5 : .dump et Intel .hex, formats communs ; un ancien .hex de la
        // v1.0 au format du Woz Monitor est encore lu (avec un conseil)
        let ext = chemin
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        if ext == formats::EXT_DUMP || ext == formats::EXT_HEX {
            match formats::lire_format_commun(&ext, &programme.octets) {
                Some(Ok(blocs)) if !blocs.is_empty() => {
                    let blocks: Vec<(u16, Vec<u8>)> = blocs
                        .into_iter()
                        .map(|b| (b.adresse as u16, b.octets))
                        .collect();
                    let run = blocks.first().map(|b| b.0);
                    return Ok(Program {
                        blocks,
                        run,
                        notes: vec![if ext == formats::EXT_HEX {
                            tr("Intel HEX").into()
                        } else {
                            tr("dump RDK").into()
                        }],
                    });
                }
                Some(Err(e)) if ext == formats::EXT_HEX && Self::est_vidage_woz(programme) => {
                    let _ = e;
                    let mut p = program::load_bytes(&programme.octets, program::Kind::Hex, None)
                        .map_err(|e| self.erreur(trf!("{0} : {1}", programme.nom, e)))?;
                    p.notes.push(tr("ancien .hex au format du Woz Monitor : renommez-le en .woz (.hex = Intel HEX)").into());
                    return Ok(p);
                }
                Some(Err(e)) => return Err(self.erreur(trf!("{0} : {1}", programme.nom, e))),
                _ => return Err(self.erreur(trf!("{0} : fichier vide", programme.nom))),
            }
        }
        let genre = program::kind_of(&chemin, Some(&programme.octets));
        // cassettes connues de la v1.0 : plages et lancement de la table
        if genre == program::Kind::Wav {
            if let Ok(imp) = apple1_core::aciwav::import_wav_bytes(&programme.octets) {
                if let Some(k) = reconnus::identifier(&imp, Some(&chemin)) {
                    let plages =
                        program::parse_ranges(k.known.ranges).map_err(|e| self.erreur(e))?;
                    let mut p = program::wav_with_ranges(&imp, &plages)
                        .map_err(|e| self.erreur(trf!("{0} : {1}", programme.nom, e)))?;
                    if !k.known.basic {
                        p.run = program::parse_addr(k.known.run_cmd.trim_end_matches('R')).ok();
                    }
                    p.notes.push(trf!("cassette reconnue : {0}", k.known.title));
                    return Ok(p);
                }
            }
        }
        program::load_bytes(&programme.octets, genre, None)
            .map_err(|e| self.erreur(trf!("{0} : {1}", programme.nom, e)))
    }

    /// Touches qui lancent le programme : la commande des réglages
    /// (`programs.json`), sinon `E2B3R` + `RUN` pour un programme BASIC (le
    /// BASIC est d'abord mis en mémoire), sinon `xxxxR`.
    fn touches_lancement(&mut self, p: &Program) -> Resultat<String> {
        if let Some(plan) = self.plan.clone().filter(|pl| !pl.run_keys.is_empty()) {
            if plan.needs_basic {
                self.assurer_basic()?;
            }
            return Ok(format!("{}\r", plan.run_keys));
        }
        if Self::est_basic(p) {
            self.assurer_basic()?;
            return Ok(format!("{BASIC_CHAUD}\rRUN\r"));
        }
        let a = p
            .run
            .or_else(|| p.blocks.first().map(|b| b.0))
            .unwrap_or(0x0300);
        Ok(format!("{a:X}R\r"))
    }

    /// v1.0 : lance un fichier trouvé par « ▶ Tester le dernier build » :
    /// source assembleur construit (ca65 / ld65 ou assembleur intégré,
    /// `apple1.toml`), listing BASIC tapé, ou programme joué comme ▶ Play.
    pub fn lancer_fichier(&mut self, chemin: &Path) -> Result<String, String> {
        use v1::library::{source_kind, Source};
        match source_kind(chemin, None) {
            Some(Source::Asm) => {
                let (p, depart) = v1::build::assemble(chemin)?;
                self.reset_et_taper("");
                self.ranger(&p.blocks).map_err(|e| e.to_string())?;
                self.depart = depart;
                self.plan = None;
                self.dernier = Some(p);
                self.m.type_text(&format!("{depart:X}R\r"));
                Ok(trf!(
                    "{0} assemblé et lancé ({1}R)",
                    chemin.display(),
                    format!("{depart:X}")
                ))
            }
            Some(Source::Basic) => {
                let texte = std::fs::read_to_string(chemin)
                    .map_err(|e| trf!("{0} : {1}", chemin.display(), e))?;
                self.lancer_source(Langage::Basic, &texte)
                    .map_err(|e| e.to_string())
            }
            _ => {
                let octets =
                    std::fs::read(chemin).map_err(|e| trf!("{0} : {1}", chemin.display(), e))?;
                let nom = chemin
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default();
                let prog = Programme {
                    nom: nom.clone(),
                    chemin: Some(chemin.to_path_buf()),
                    octets,
                };
                self.jouer(&prog).map_err(|e| e.to_string())?;
                Ok(trf!("{0} lancé", nom))
            }
        }
    }

    /// Les réglages de `chemin` viennent d'être enregistrés : ils comptent
    /// dès le prochain Charger ou ▶ Play.
    pub fn reglages_changes(&mut self, chemin: &Path) {
        if self.dernier_chemin.as_deref() == Some(chemin) {
            self.plan = None;
            self.dernier = None;
        }
        self.noter(trf!(
            "réglages de {0} enregistrés : ils comptent au prochain Charger ou ▶",
            chemin
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default()
        ));
    }

    /// Dernier fichier chargé ou lancé depuis la bibliothèque.
    pub fn dernier_chemin(&self) -> Option<&Path> {
        self.dernier_chemin.as_deref()
    }

    /// Fenêtre « Projets GitHub » et suites du réseau.
    pub fn dessiner_github(
        &mut self,
        ctx: &eframe::egui::Context,
        f: &mut projets_github::FenetreGithub,
    ) {
        let biblio = self.bibliotheque();
        let mut projets = std::mem::take(&mut self.opts.github);
        let (change, mut suites) = f.dessiner(ctx, &biblio, &mut projets);
        self.opts.github = projets;
        if change {
            self.enregistrer_options();
        }
        suites.extend(f.evenements());
        for s in suites {
            match s {
                projets_github::Suite::Message(m, false) => self.noter(m),
                projets_github::Suite::Message(m, true) => {
                    let _ = self.erreur(m);
                }
                projets_github::Suite::Lancer(chemin, origine) => {
                    match self.lancer_fichier(&chemin) {
                        Ok(m) => self.noter(trf!("{0} — {1}", origine, m)),
                        Err(e) => {
                            let _ = self.erreur(trf!("{0} — {1}", origine, e));
                        }
                    }
                }
            }
        }
    }

    pub(crate) fn source(programme: &Programme) -> Option<Langage> {
        let ext = Path::new(&programme.nom)
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        match Langage::depuis_extension(&ext) {
            l @ (Langage::Basic | Langage::Assembleur) => Some(l),
            _ => None,
        }
    }

    pub(crate) fn document(programme: &Programme, langage: Langage) -> DocumentEditeur {
        DocumentEditeur {
            titre: programme.nom.clone(),
            chemin: programme.chemin.clone(),
            langage,
            texte: String::from_utf8_lossy(&programme.octets).into_owned(),
        }
    }

    /// `▶` de la Bibliothèque : par la cassette (`cassette` : réglage
    /// « chargement par la cassette », ou `📼`) ou directement en mémoire.
    fn jouer_mode(&mut self, programme: &Programme, cassette: bool) -> Resultat<()> {
        self.dernier_chemin = programme.chemin.clone().or(self.dernier_chemin.take());
        if let Some(l) = Self::source(programme) {
            return self
                .editeur_lancer(&Self::document(programme, l))
                .map(|m| self.noter(m));
        }
        let p = self.programme_de(programme)?;
        // BASIC d'abord (avant le RESET), puis les touches de lancement
        let lancer = self.touches_lancement(&p)?;
        if cassette {
            return self.charger_par_cassette(programme, p, Some(lancer));
        }
        self.reset_et_taper("");
        self.ranger(&p.blocks)?;
        self.dernier = Some(p);
        self.executer(programme)
    }

    /// Contrat 1.3.0 : `▶` et `📼` de la Bibliothèque ont du sens pour ce
    /// fichier (un programme, un vidage ou une cassette ; pas un source, un
    /// dessin ni une image).
    pub(crate) fn chargeable(programme: &Programme) -> bool {
        let ext = Path::new(&programme.nom)
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        if ext == "txt" {
            return Self::est_vidage_woz(programme);
        }
        matches!(
            ext.as_str(),
            "wav"
                | "wave"
                | "aif"
                | "aiff"
                | "bin"
                | "prg"
                | "mon"
                | "woz"
                | "hex"
                | "dump"
                | "apl"
        )
    }
}

impl BiblioMemoire for MachineApple1 {
    /// v1.0 (`library::describe`) : nature du fichier, lignes ou plages
    /// d'adresses, commande de lancement. Les cassettes ne sont pas décodées
    /// ici (trop long pour l'affichage) : leur durée seulement.
    fn biblio_description(&self, programme: &Programme) -> Option<String> {
        description_programme(programme)
    }
    fn charger(&mut self, programme: &Programme) -> Resultat<()> {
        self.dernier_chemin = programme.chemin.clone().or(self.dernier_chemin.take());
        if let Some(l) = Self::source(programme) {
            return self
                .injecter(&Self::document(programme, l))
                .map(|m| self.noter(m));
        }
        let p = self.programme_de(programme)?;
        if self.opts.cassette {
            return self.charger_par_cassette(programme, p, None);
        }
        let n = self.ranger(&p.blocks)?;
        if let Some((a, _)) = p.blocks.first() {
            if !Self::est_basic(&p) {
                self.depart = *a;
            }
        }
        let notes: String = p.notes.iter().map(|n| trf!(" ; {0}", n)).collect();
        self.noter(format!(
            "{} : {n} octets chargés ({}){notes}",
            programme.nom,
            p.ranges()
                .iter()
                .map(|(a, b)| format!("${a:04X}-${b:04X}"))
                .collect::<Vec<_>>()
                .join(", ")
        ));
        self.erreurs.clear();
        self.dernier = Some(p);
        Ok(())
    }
    fn jouer(&mut self, programme: &Programme) -> Resultat<()> {
        let cassette = self.opts.cassette;
        self.jouer_mode(programme, cassette)
    }
    /// Contrat 1.3.0 : `📼` (charger par la cassette, puis lancer).
    fn par_cassette_possible(&self, programme: &Programme) -> bool {
        Self::chargeable(programme)
    }
    fn jouer_par_cassette(&mut self, programme: &Programme) -> Resultat<String> {
        self.jouer_mode(programme, true)?;
        Ok(self.message.clone().unwrap_or_default())
    }
    /// Contrat 1.3.0 : `▶` avec l'adresse de lancement réglée dans le `⚙`
    /// de la Bibliothèque : `adresseR` au Woz Monitor.
    fn executer_a(&mut self, programme: &Programme, adresse: Adresse) -> Resultat<()> {
        let Ok(a) = u16::try_from(adresse) else {
            return Err(self.erreur(trf!(
                "{0} : adresse ${1} hors de la mémoire de l'Apple 1 ($0000-$FFFF)",
                programme.nom,
                format!("{adresse:X}")
            )));
        };
        let touches = format!("{a:X}R\r");
        self.depart = a;
        self.m.type_text(&touches);
        self.noter(format!("{} : {}", programme.nom, touches.trim()));
        Ok(())
    }
    fn executer(&mut self, programme: &Programme) -> Resultat<()> {
        let Some(p) = self.dernier.clone() else {
            return Err(self.erreur(tr("aucun programme chargé")));
        };
        let touches = self.touches_lancement(&p)?;
        self.m.type_text(&touches);
        self.noter(format!(
            "{} : {}",
            programme.nom,
            touches.replace('\r', " ").trim()
        ));
        Ok(())
    }
    fn double_clic_charge(&self, programme: &Programme) -> bool {
        let ext = Path::new(&programme.nom)
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        let chemin = programme
            .chemin
            .clone()
            .unwrap_or_else(|| PathBuf::from(&programme.nom));
        // .txt : vidage du Woz Monitor ou dessin ASCII (sinon ouvert dans l'éditeur)
        let txt =
            ext == "txt" && (Self::est_vidage_woz(programme) || Self::est_art(programme, &chemin));
        txt || matches!(
            ext.as_str(),
            "wav"
                | "wave"
                | "aif"
                | "aiff"
                | "bin"
                | "prg"
                | "mon"
                | "woz"
                | "hex"
                | "dump"
                | "apl"
                | "png"
                | "jpg"
                | "jpeg"
        )
    }
}

#[cfg(test)]
mod tests_bibliotheque {
    use super::*;
    use rdk_pilotes::{GenreFormat, Machine};

    fn programme(relatif: &str) -> Programme {
        let racine = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let chemin = racine.join(relatif);
        Programme {
            nom: chemin.file_name().unwrap().to_string_lossy().into_owned(),
            octets: std::fs::read(&chemin).unwrap(),
            chemin: Some(chemin),
        }
    }

    /// rdk-apple1#29 : un .inc est un texte (éditeur), pas un binaire à lancer.
    #[test]
    fn inc_ouvert_dans_l_editeur() {
        let f = MachineApple1::new(std::env::temp_dir()).manifeste_formats();
        let inc = f
            .iter()
            .find(|x| x.extension == "inc")
            .expect("inc déclaré");
        assert!(matches!(inc.genre, GenreFormat::Texte));
        for nom in ["docs/exemples/asm/apple1.inc", "docs/exemples/asm/gen2.inc"] {
            let d = description_programme(&programme(nom)).unwrap();
            assert!(d.starts_with("Fichier d'inclusion"), "{nom} : {d}");
        }
    }

    /// rdk-apple1#30 : les 11 dessins du dossier Art ASCII sont reconnus.
    #[test]
    fn dessins_reconnus_comme_art() {
        let dossier = Path::new(env!("CARGO_MANIFEST_DIR")).join("../apple1-gui/ascii");
        let mut n = 0;
        for e in std::fs::read_dir(&dossier).unwrap() {
            let p = e.unwrap().path();
            if p.extension().is_none_or(|x| x != "txt") {
                continue;
            }
            // tel qu'installé : Biblio/Art ASCII/<nom>.txt
            let chemin = PathBuf::from("Biblio")
                .join(art::DOSSIER)
                .join(p.file_name().unwrap());
            let prog = Programme {
                nom: p.file_name().unwrap().to_string_lossy().into_owned(),
                octets: std::fs::read(&p).unwrap(),
                chemin: Some(chemin),
            };
            let d = description_programme(&prog).unwrap();
            assert!(d.starts_with("Art ASCII"), "{} : {d}", prog.nom);
            n += 1;
        }
        assert_eq!(n, 11);
    }

    #[test]
    fn vidage_sans_adresse_accentue() {
        let e = program::load_bytes(b"A9 01", program::Kind::Hex, None).unwrap_err();
        assert!(e.contains("données sans adresse"), "{e}");
    }
}
