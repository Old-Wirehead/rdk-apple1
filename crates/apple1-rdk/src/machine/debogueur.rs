//! Débogueur et désassembleur : exécution pas à pas, points d'arrêt,
//! registres, étiquettes.

use crate::i18n::tr;
use crate::{contrat_1_1, trf, MachineApple1};
use apple1_core::debug;
use apple1_core::debug::{Mission, Stop, Symbols, VarValue};
use rdk_pilotes::pilotes::debogueur_memoire::DebogueurMemoire;
use rdk_pilotes::pilotes::debogueur_processeur::{DebogueurProcesseur, REGISTRES_6502};
use rdk_pilotes::pilotes::desassembleur_memoire::DesassembleurMemoire;
use rdk_pilotes::pilotes::dump_memoire::DumpMemoire;
use rdk_pilotes::{
    Adresse, CommandeExecution, ErreurPilote, LigneDesassemblee, Marche, Processeur, Registre,
    Resultat, Variable,
};

/// Étiquettes du Woz Monitor et de l'ACI pour le désassembleur.
///
/// 2.0 (rdk-apple1#34) : des noms que l'assembleur sait relire (pas de
/// tiret, lu comme une soustraction) ; ceux de la GEN2 sont ceux de
/// `gen2.inc` (SS_GR, SS_LORES…).
pub const ETIQUETTES: &[(u16, &str)] = &[
    (0xFF00, "RESET"),
    (0xFF0F, "NOTCR"),
    (0xFF1A, "ESCAPE"),
    (0xFF1F, "GETLINE"),
    (0xFF29, "NEXTCHAR"),
    (0xFFDC, "PRBYTE"),
    (0xFFE5, "PRHEX"),
    (0xFFEF, "ECHO"),
    (0xC100, "ACI"),
    (0xC170, "ACI_WRITE"),
    (0xC18D, "ACI_READ"),
    (0xD010, "KBD"),
    (0xD011, "KBDCR"),
    (0xD012, "DSP"),
    (0xD013, "DSPCR"),
    (0xE000, "BASIC"),
    (0xE2B3, "BASIC_CHAUD"),
    (0xC250, "SS_GR"),
    (0xC251, "SS_TEXT"),
    (0xC252, "SS_FULL"),
    (0xC253, "SS_MIX"),
    (0xC254, "SS_PAGE1"),
    (0xC255, "SS_PAGE2"),
    (0xC256, "SS_LORES"),
    (0xC257, "SS_HIRES"),
    (0xCC00, "VDP_DATA"),
    (0xCC01, "VDP_CTRL"),
];

pub(crate) fn symboles_de_base() -> Symbols {
    ETIQUETTES
        .iter()
        .map(|(a, n)| (*a, n.to_string()))
        .collect()
}

impl MachineApple1 {
    /// Contrat 1.1.0 : points d'arrêt posés dans le débogueur de la v1.0.
    pub(crate) fn appliquer_arrets(&mut self) {
        self.dbg.breaks = self.arrets.adresses_completes(&self.lignes_asm);
        self.dbg.basic_breaks = self.arrets.basic.clone();
    }

    fn arret_debogueur(&mut self, s: Stop) {
        self.marche = Marche::Pause;
        let pc = self.m.cpu.pc;
        self.noter(match s {
            Stop::Break(a) => trf!("point d'arrêt en ${0}", format!("{:04X}", a)),
            Stop::BasicLine(l) | Stop::BasicBreak(l) => trf!("BASIC : ligne {0}", l),
            Stop::Jam => trf!("6502 bloqué (opcode JAM) en ${0}", format!("{:04X}", pc)),
            Stop::Pause | Stop::Step => trf!("arrêt en ${0}", format!("{:04X}", pc)),
        });
    }

    pub(crate) fn mener(&mut self, cycles: u64) {
        match self.dbg.run(&mut self.m, cycles) {
            Some(s) => self.arret_debogueur(s),
            None => {
                self.marche = if self.dbg.paused {
                    Marche::Pause
                } else {
                    Marche::Marche
                }
            }
        }
    }
}

impl DebogueurMemoire for MachineApple1 {
    fn debogueur_lire(&self, adresse: Adresse) -> Option<u8> {
        self.dump_lire(adresse)
    }
    fn debogueur_ecrire(&mut self, adresse: Adresse, valeur: u8) -> Resultat<()> {
        self.dump_ecrire(adresse, valeur)
    }
    fn debogueur_variables(&self) -> Vec<Variable> {
        if !self.basic_present() {
            return Vec::new();
        }
        let lire = |a: u16| self.m.board.peek(a);
        // comme la v1.0, la ligne BASIC en cours, lue dans le pointeur de
        // l'interpréteur ; programme fini, c'est la dernière ligne exécutée
        let ligne = debug::basic_current_line(&lire).map(|l| Variable {
            nom: tr("Ligne en cours").into(),
            valeur: l.to_string(),
        });
        let variables = debug::basic_vars(&lire).into_iter().map(|v| {
            let valeur = match &v.value {
                VarValue::Str(s, _) => format!("\"{s}\""),
                VarValue::Int(l) if l.len() == 1 => l[0].to_string(),
                VarValue::Int(l) => format!(
                    "({})",
                    l.iter()
                        .take(16)
                        .map(|x| x.to_string())
                        .collect::<Vec<_>>()
                        .join(", ")
                ),
            };
            Variable {
                nom: v.name,
                valeur,
            }
        });
        ligne.into_iter().chain(variables).collect()
    }
}

impl DebogueurProcesseur for MachineApple1 {
    fn processeur(&self) -> Processeur {
        Processeur::M6502
    }
    fn registres(&self) -> Vec<Registre> {
        let c = &self.m.cpu;
        let valeurs = [
            c.a as u32,
            c.x as u32,
            c.y as u32,
            c.sp as u32,
            c.pc as u32,
            c.p as u32,
        ];
        REGISTRES_6502
            .iter()
            .zip(valeurs)
            .map(|(n, v)| Registre {
                nom: n.to_string(),
                valeur: v,
                bits: if *n == "PC" { 16 } else { 8 },
            })
            .collect()
    }
    fn ecrire_registre(&mut self, nom: &str, valeur: u32) -> Resultat<()> {
        let c = &mut self.m.cpu;
        match nom {
            "A" => c.a = valeur as u8,
            "X" => c.x = valeur as u8,
            "Y" => c.y = valeur as u8,
            "S" => c.sp = valeur as u8,
            "PC" => c.pc = valeur as u16,
            "P" => c.p = valeur as u8 | apple1_core::cpu::FLAG_U,
            _ => {
                return Err(ErreurPilote::Message(trf!(
                    "registre inconnu du 6502 : {0}",
                    nom
                )))
            }
        }
        Ok(())
    }
    fn commande(&mut self, commande: CommandeExecution) -> Resultat<()> {
        let budget = self.m.board.config.timing.secs_to_cycles(2.0);
        match commande {
            CommandeExecution::Pas => {
                self.dbg.go(Mission::Into);
                self.mener(1_000);
            }
            CommandeExecution::ParDessus => {
                self.dbg.over(&self.m);
                self.mener(budget);
            }
            CommandeExecution::Sortir => {
                self.dbg.out(&self.m);
                self.mener(budget);
            }
            CommandeExecution::Continuer => {
                self.dbg.cont();
                self.marche = Marche::Marche;
            }
            CommandeExecution::Pause => {
                self.dbg.pause();
                self.marche = Marche::Pause;
            }
            CommandeExecution::ExecuterJusqua(a) => {
                self.dbg.go(Mission::To(a as u16));
                self.mener(budget);
            }
        }
        Ok(())
    }
    /// Contrat 1.1.0 : marge de l'Éditeur et rubrique du Débogueur.
    fn points_arret(&mut self, points: &[rdk_pilotes::PointArret]) -> Resultat<()> {
        self.arrets = contrat_1_1::Arrets::depuis(points);
        self.appliquer_arrets();
        Ok(())
    }
}

impl DesassembleurMemoire for MachineApple1 {
    fn desassembleur_lire(&self, adresse: Adresse) -> Option<u8> {
        self.dump_lire(adresse)
    }
    /// v1.0 : « Aller » accepte une étiquette (Woz Monitor, ACI, programme
    /// assemblé), sans tenir compte de la casse.
    fn desassembleur_symbole(&self, nom: &str) -> Option<Adresse> {
        let nom = nom.trim().trim_end_matches(':');
        self.symboles
            .iter()
            .find(|(_, n)| n.eq_ignore_ascii_case(nom))
            .map(|(a, _)| *a as Adresse)
    }
    fn desassembler(&self, adresse: Adresse) -> Option<LigneDesassemblee> {
        if adresse > 0xFFFF {
            return None;
        }
        let l = debug::disasm(&|a| self.m.board.peek(a), adresse as u16, &self.symboles);
        let texte = match self.symboles.get(&l.addr) {
            Some(n) => trf!("{0}: {1}", n, l.text),
            None => l.text,
        };
        Some(LigneDesassemblee {
            adresse: l.addr as Adresse,
            octets: l.bytes,
            texte,
        })
    }
    fn desassembleur_depart(&self) -> Adresse {
        self.depart as Adresse
    }
}
