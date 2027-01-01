//! Touches de l'hôte vers le clavier de l'Apple 1 (pilote `clavier-machine` ;
//! le dessin du clavier est dans [`crate::clavier`]).

use crate::{clavier, trf, MachineApple1};
use rdk_pilotes::pilotes::clavier_machine::ClavierMachine;
use rdk_pilotes::ToucheHote;

impl ClavierMachine for MachineApple1 {
    fn touche_machine(&mut self, touche: &ToucheHote, appuyee: bool) {
        if !appuyee {
            return;
        }
        if touche.caractere.is_none() {
            match touche.nom.as_str() {
                // la touche Maj du clavier de l'hôte (interface commune #106)
                // arrive avec `maj` : le caractère tapé en tient déjà compte
                // (« 1 » se tape avec Maj sur un clavier français)
                clavier::MAJ if touche.maj => return,
                clavier::MAJ => {
                    self.maj = !self.maj;
                    return;
                }
                clavier::CTRL => {
                    self.ctrl = !self.ctrl;
                    return;
                }
                _ => {}
            }
        }
        // v1.0 : Ctrl+V tape le presse-papiers au clavier de l'Apple 1
        if touche.ctrl
            && touche
                .caractere
                .map(|c| c.eq_ignore_ascii_case(&'v'))
                .unwrap_or(touche.nom.eq_ignore_ascii_case("v"))
        {
            if let Some(texte) = self.contexte.get().and_then(|ctx| {
                ctx.input(|i| {
                    i.events.iter().find_map(|e| {
                        if let eframe::egui::Event::Paste(t) = e {
                            Some(t.clone())
                        } else {
                            None
                        }
                    })
                })
            }) {
                let n = texte.chars().count();
                self.m.type_text(
                    &texte
                        .replace("\r\n", "\r")
                        .replace('\n', "\r")
                        .to_ascii_uppercase(),
                );
                self.noter(trf!("presse-papiers tapé au clavier ({0} caractères)", n));
                return;
            }
        }
        let code = clavier::code_apple1(touche, self.maj, self.ctrl);
        self.maj = false;
        self.ctrl = false;
        if let Some(c) = code {
            self.m.press_key(c);
        }
    }
}
