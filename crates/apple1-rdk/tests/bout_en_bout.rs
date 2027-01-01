//! Essais de bout en bout de l'Apple 1 2.0 par les pilotes de
//! RDK-Interface-Commune (sans fenêtre).

use apple1_rdk::{MachineApple1, FREQUENCE_CASSETTE};
use rdk_pilotes::pilotes::{
    biblio_memoire::BiblioMemoire, cassette_machine::CassetteMachine,
    clavier_machine::ClavierMachine, debogueur_memoire::DebogueurMemoire,
    debogueur_processeur::DebogueurProcesseur, desassembleur_memoire::DesassembleurMemoire,
    dump_memoire::DumpMemoire, editeur_machine::EditeurMachine, editeur_memoire::EditeurMemoire,
    machine_etat::MachineEtatPilote, video_couleur::VideoCouleur, video_numerique::VideoNumerique,
};
use rdk_pilotes::*;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

/// Un dossier de kit neuf par machine (les réglages des cartes y sont écrits).
fn dossier_neuf() -> PathBuf {
    static N: AtomicUsize = AtomicUsize::new(0);
    let d = std::env::temp_dir().join(format!(
        "rdk-apple1-essai-{}-{}",
        std::process::id(),
        N.fetch_add(1, Ordering::SeqCst)
    ));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn machine() -> MachineApple1 {
    machine_dans(dossier_neuf())
}

fn machine_dans(dossier: PathBuf) -> MachineApple1 {
    let mut m = MachineApple1::new(dossier);
    m.coeur_mut().board.config.display_throttle = false;
    assert!(m.jusqua_attente(3_000_000));
    m
}

fn touche(nom: &str, c: Option<char>) -> ToucheHote {
    ToucheHote {
        nom: nom.into(),
        caractere: c,
        ..ToucheHote::default()
    }
}

fn taper(m: &mut MachineApple1, texte: &str) {
    for c in texte.chars() {
        let t = if c == '\n' {
            touche("Entrée", None)
        } else {
            touche(&c.to_string(), Some(c))
        };
        m.touche_machine(&t, true);
        m.touche_machine(&t, false);
        // une touche à la fois, comme un humain
        m.jusqua_attente(200_000);
    }
}

fn doc(langage: Langage, texte: &str) -> DocumentEditeur {
    DocumentEditeur {
        titre: "essai".into(),
        chemin: None,
        langage,
        texte: texte.into(),
    }
}

#[test]
fn identite_et_manifeste() {
    let m = machine();
    assert_eq!(m.machine_nom(), "Apple 1");
    // titre propre à la 2.0 (rdk-apple1#26)
    assert_eq!(m.machine_titre_fenetre(), "Retro Dev Kit Apple 1 2.0.0");
    assert_eq!(m.machine_version(), "2.0.0");
    assert_eq!(
        m.manifeste_moniteurs(),
        vec![Moniteur::Monochrome, Moniteur::Couleur]
    );
    assert!(m.couleur_disponible());
    let pal = m.palette();
    assert_eq!(pal.len(), 16);
    assert_eq!(
        (pal[0].nom.as_str(), pal[15].nom.as_str(), pal[15].gris),
        ("noir", "blanc", 255)
    );
    let ids: Vec<String> = m
        .manifeste_boutons_peripheriques()
        .into_iter()
        .map(|b| b.id)
        .collect();
    // contrat 1.3.0 : ⏺ et 🔊 passent au groupe Cassette commun
    for id in ["aci-enregistrer", "son-cassette"] {
        assert!(!ids.iter().any(|i| i == id), "{id} : {ids:?}");
    }
    for id in [
        apple1_rdk::BOUTON_GEN2,
        apple1_rdk::BOUTON_PLAB,
        apple1_rdk::BOUTON_ASCII,
        apple1_rdk::BOUTON_SAUVER,
        apple1_rdk::BOUTON_REGLAGES_ECRAN,
        apple1_rdk::BOUTON_ECRAN_VINTAGE,
        apple1_rdk::BOUTON_CHARGEMENT_CASSETTE,
        apple1_rdk::BOUTON_EXEMPLES,
    ] {
        assert!(ids.iter().any(|i| i == id), "{id} : {ids:?}");
    }
    assert!(m
        .manifeste_dossiers_bibliotheque()
        .iter()
        .any(|d| d == "GEN2 COLOR"));
    assert!(m.manifeste_clavier_au_demarrage());
    assert!(m.manifeste_a_programmateur_prom());
    let c = m
        .manifeste_clavier()
        .expect("clavier dessiné par le manifeste");
    assert!(c.titre.contains("QWERTY") && c.titre.contains("sans pavé numérique"));
    let ecrans = m.manifeste_ecrans_assistant();
    assert!(ecrans[0].titre.contains("Apple 1"));
    assert_eq!(m.processeur(), Processeur::M6502);
    let noms: Vec<String> = m.registres().into_iter().map(|r| r.nom).collect();
    assert_eq!(noms, ["A", "X", "Y", "S", "PC", "P"]);
    assert_eq!(m.pilotes_syntaxe().len(), 2);
}

#[test]
fn wozmon_au_demarrage_et_clavier_reel() {
    let mut m = machine();
    assert!(m.texte_ecran().starts_with('\\'), "{}", m.texte_ecran());
    taper(&mut m, "ff00.ff07\n");
    assert!(
        m.texte_ecran().contains("FF00: D8 58 A0 7F 8C 12 D0 A9"),
        "{}",
        m.texte_ecran()
    );
    let mut m2 = m;
    let img = m2.image(Moniteur::Monochrome).expect("image monochrome");
    // 2.0 : image calculée à 3 fois 280 × 192 (écran vintage de la v1.0)
    assert_eq!((img.largeur, img.hauteur), (840, 576));
    assert!(
        m2.image(Moniteur::Couleur).is_none(),
        "sans carte, le moniteur couleur n'a pas d'image"
    );
}

#[test]
fn touches_remanentes_du_clavier_dessine() {
    let mut m = machine();
    m.touche_machine(&touche("Maj", None), true);
    m.touche_machine(&touche("1", Some('1')), true);
    m.jusqua_attente(500_000);
    assert!(m.texte_ecran().contains('!'), "{}", m.texte_ecran());
}

#[test]
fn assembleur_lancer_et_desassembler() {
    let mut m = machine();
    let src = "  .org $0300\nstart: LDX #0\nloop: LDA msg,X\n  BEQ done\n  JSR $FFEF\n  INX\n  BNE loop\ndone: JMP $FF1F\nmsg: .byte $C8, $C9, 0\n";
    let r = m
        .editeur_lancer(&doc(Langage::Assembleur, src))
        .expect("lancer");
    assert!(r.contains("$0300"), "{r}");
    assert!(m.jusqua_attente(5_000_000));
    assert!(m.texte_ecran().contains("HI"), "{}", m.texte_ecran());
    let l = m.desassembler(0x0300).unwrap();
    assert!(
        l.texte.contains("LDX") && l.texte.starts_with("start"),
        "{}",
        l.texte
    );
    assert_eq!(m.desassembleur_depart(), 0x0300);
    assert!(m.desassembler(0xFF00).unwrap().texte.starts_with("RESET"));
}

#[test]
fn erreurs_de_l_editeur() {
    let mut m = machine();
    assert!(m
        .editeur_lancer(&doc(Langage::Assembleur, "  .org $0300\n  LDQ #1\n"))
        .is_err());
    assert!(m
        .injecter(&doc(Langage::Basic, "10 PRINT \"A\"\n20 LIST\n"))
        .is_err());
    assert!(m.editeur_lancer(&doc(Langage::Texte, "x")).is_err());
    assert!(!m.etat().erreurs.is_empty());
}

#[test]
fn basic_g2_integre_tape_le_listing() {
    // v1.0 : RDK G2 Basic par défaut, listing tapé (E000R, lignes), puis RUN
    let mut m = machine();
    assert!(m.options().basic_g2);
    let r = m
        .editeur_lancer(&doc(
            Langage::Basic,
            "10 FOR I = 1 TO 3\n20 PRINT \"HELLO \"; I\n30 NEXT I\n40 END\n",
        ))
        .expect("lancer");
    assert!(r.contains("RDK G2 Basic") && r.contains("RUN"), "{r}");
    assert!(m.g2_present());
    assert!(m.jusqua_attente(80_000_000));
    let t = m.texte_ecran();
    assert!(t.contains("HELLO 1") && t.contains("HELLO 3"), "{t}");
    assert!(
        m.debogueur_variables()
            .iter()
            .any(|v| v.nom == "I" && v.valeur == "4"),
        "{:?}",
        m.debogueur_variables()
    );
    ligne_en_cours(&mut machine());
    // ⬇ RAM : tapé sans RUN
    let mut m = machine();
    assert!(m.injection_possible(&Langage::Basic));
    let r = m
        .injecter(&doc(Langage::Basic, "10 PRINT \"OK\"\n"))
        .expect("injecter");
    assert!(r.contains("RUN ou LIST"), "{r}");
    assert!(m.jusqua_attente(30_000_000));
    m.taper("LIST\n");
    assert!(m.jusqua_attente(30_000_000));
    assert!(
        m.texte_ecran().contains("10 PRINT \"OK\""),
        "{}",
        m.texte_ecran()
    );
}

/// rdk-apple1#17 : ligne BASIC en cours dans le débogueur et octets libres
/// dans le message de ▶ Lancer, comme la v1.0.
fn ligne_en_cours(m: &mut MachineApple1) {
    let ligne = |m: &MachineApple1| {
        m.debogueur_variables()
            .into_iter()
            .find(|v| v.nom == "Ligne en cours")
            .map(|v| v.valeur)
    };
    let source = "10 X = 1\n20 GOTO 20\n";
    let r = m
        .editeur_lancer(&doc(Langage::Basic, source))
        .expect("lancer");
    let l = apple1_core::intbasic::tokenize(source);
    let (lomem, himem) = apple1_core::intbasic::layout(l.size(), None);
    let libres = himem as usize - lomem as usize - l.size();
    assert!(
        r.contains(&format!("{libres} octets libres pour les variables")),
        "{r}"
    );
    m.jusqua_attente(10_000_000);
    assert_eq!(ligne(m).as_deref(), Some("20"));
    // la ligne vient en tête, les variables suivent
    let v = m.debogueur_variables();
    assert_eq!(v[0].nom, "Ligne en cours");
    assert!(v.iter().any(|v| v.nom == "X" && v.valeur == "1"), "{v:?}");
    // le programme suivant ne garde pas la ligne du précédent
    m.editeur_lancer(&doc(Langage::Basic, "100 GOTO 100\n"))
        .expect("lancer");
    m.jusqua_attente(10_000_000);
    assert_eq!(ligne(m).as_deref(), Some("100"));
}

/// Une copie du BASIC sous un autre nom : on dit comment la renommer, sans
/// demander de redémarrer ; renommée, elle est reconnue.
#[test]
fn rom_sous_un_autre_nom() {
    use pilotes::rom_machine::RomMachine;
    let mut m = machine();
    let rom = m.bibliotheque().join("ROM");
    std::fs::create_dir_all(&rom).unwrap();
    std::fs::write(rom.join("apple1basic.bin"), faux_basic()).unwrap();
    let (jeu, absente) = roms(&mut m, None);
    let v = m.rom_identifier(&jeu, &absente);
    assert!(
        !v.reconnues
            && v.message.contains("apple1basic.bin")
            && v.message.contains("« Rechercher les ROM » dans ⚙ Préférences → ROM")
            && !v.message.contains("redémarr"),
        "{}",
        v.message
    );
    let (jeu, trouvee) = roms(&mut m, Some(faux_basic()));
    assert!(m.rom_identifier(&jeu, &trouvee).reconnues);
}

/// ROM trouvées comme la partie commune les transmet (0.1.5).
fn roms(
    m: &mut MachineApple1,
    octets: Option<Vec<u8>>,
) -> (
    pilotes::rom_machine::JeuRom,
    Vec<pilotes::rom_machine::RomTrouvee>,
) {
    use pilotes::rom_machine::{PresenceRom, RomTrouvee};
    let jeu = m.manifeste_roms().remove(0);
    let attendue = jeu.roms[0].clone();
    assert_eq!(
        (attendue.fichier.as_str(), attendue.taille),
        ("integer_basic.bin", 4096)
    );
    let t = match octets {
        Some(o) => RomTrouvee {
            attendue,
            chemin: None,
            presence: PresenceRom::Presente,
            octets: o,
        },
        None => RomTrouvee {
            attendue,
            chemin: None,
            presence: PresenceRom::Absente,
            octets: Vec::new(),
        },
    };
    (jeu, vec![t])
}

/// Faux BASIC (jamais l'original) : juste la signature reconnue.
fn faux_basic() -> Vec<u8> {
    let mut o = vec![0xEAu8; 4096];
    o[0] = 0x4C;
    o[0x86B..0x86F].copy_from_slice(&[0x85, 0xDC, 0x84, 0xDD]);
    o
}

#[test]
fn basic_d_origine_sans_copie_de_l_utilisateur() {
    use pilotes::rom_machine::{ModeRom, RomMachine};
    let mut m = machine();
    assert_eq!(m.mode_rom(), ModeRom::Emulation);
    let (jeu, absente) = roms(&mut m, None);
    let v = m.rom_identifier(&jeu, &absente);
    assert!(
        !v.reconnues && v.message.contains("integer_basic.bin"),
        "{}",
        v.message
    );
    // sans copie : « ROM réelle » retombe sur l'émulation (RDK G2 Basic)
    let r = m.rom_appliquer(ModeRom::RomReelle, &absente).unwrap();
    assert!(r.contains("RDK G2 Basic"), "{r}");
    assert_eq!(m.mode_rom(), ModeRom::Emulation);
    assert!(m.options().basic_g2);
    // un fichier de la bonne taille mais sans la signature est refusé
    let (_, autre) = roms(&mut m, Some(vec![0u8; 4096]));
    assert!(!m.rom_identifier(&jeu, &autre).reconnues);
    // RDK G2 Basic n'est pas pris pour l'original
    assert!(MachineApple1::reconnaitre_basic(&[0u8; 100]).is_err());
}

#[test]
fn rom_reelle_avec_une_copie_reconnue() {
    use pilotes::rom_machine::{ModeRom, RomMachine};
    let mut m = machine();
    let (jeu, trouvee) = roms(&mut m, Some(faux_basic()));
    assert!(m.rom_identifier(&jeu, &trouvee).reconnues);
    let r = m.rom_appliquer(ModeRom::RomReelle, &trouvee).unwrap();
    assert!(r.contains("ROM réelle"), "{r}");
    assert_eq!(m.mode_rom(), ModeRom::RomReelle);
    assert!(!m.options().basic_g2);
    let r = m.rom_appliquer(ModeRom::Emulation, &[]).unwrap();
    assert!(r.contains("Émulation"), "{r}");
    assert!(m.options().basic_g2);
}

#[test]
fn carte_gen2_sur_le_moniteur_couleur() {
    let dossier = dossier_neuf();
    let mut m = machine_dans(dossier.clone());
    m.manifeste_basculer_peripherique(apple1_rdk::BOUTON_GEN2);
    assert!(m.coeur().board.config.color_card);
    assert!(m.etat().peripheriques_actifs.iter().any(|p| p == "GEN2"));
    // LORES plein écran, page 1 : couleur 1 (magenta) partout
    let prog = "  .org $0300\n  LDA $C250\n  LDA $C252\n  LDA $C254\n  LDA $C256\n  LDA #$11\n  LDX #0\nl: STA $0400,X\n  STA $0500,X\n  STA $0600,X\n  STA $0700,X\n  INX\n  BNE l\n  JMP $FF1F\n";
    m.editeur_lancer(&doc(Langage::Assembleur, prog)).unwrap();
    assert!(m.jusqua_attente(10_000_000));
    m.machine_avancer(Duration::from_millis(40));
    // avec l'écran vintage (défaut de la v1.0) : image calculée à 3 fois
    assert_eq!(m.image(Moniteur::Couleur).unwrap().largeur, 840);
    // sans : l'image native agrandie 3 fois, pixels purs, même taille
    m.options_mut().ecran.actif = false;
    let img = m.image(Moniteur::Couleur).expect("image GEN2");
    assert_eq!((img.largeur, img.hauteur), (840, 576));
    let magenta = m.palette()[1].rvb;
    assert_eq!(
        &img.pixels[(140 * 3) * 840 + 100 * 3][..3],
        &magenta[..],
        "pixel LORES magenta"
    );
    assert!(
        m.etat()
            .complements
            .iter()
            .any(|c| c.0 == "GEN2" && c.1.contains("LORES")),
        "{:?}",
        m.etat().complements
    );
    // le terminal reste sur le moniteur monochrome
    assert!(m.image(Moniteur::Monochrome).is_some());
    // réglage gardé dans le dossier du kit
    m.manifeste_basculer_peripherique(apple1_rdk::BOUTON_GEN2_50HZ);
    let m2 = machine_dans(dossier);
    assert!(m2.options().gen2 && m2.options().gen2_50hz);
    assert!(m2.coeur().board.config.color_card && m2.coeur().board.config.color_50hz);
}

#[test]
fn carte_plab_sur_le_moniteur_couleur() {
    let mut m = machine();
    m.manifeste_basculer_peripherique(apple1_rdk::BOUTON_PLAB);
    assert!(m.coeur().board.config.plab_card);
    let img = m.image(Moniteur::Couleur).expect("image P-LAB");
    assert_eq!((img.largeur, img.hauteur), (768, 576));
    assert!(m.etat().complements.iter().any(|c| c.0 == "P-LAB"));
    // NMI et CodeTank (absent : message d'aide)
    m.manifeste_basculer_peripherique(apple1_rdk::BOUTON_PLAB_NMI);
    assert!(m.coeur().board.config.plab_nmi);
    m.manifeste_basculer_peripherique(apple1_rdk::BOUTON_CODETANK);
    assert!(
        m.etat().erreurs.iter().any(|e| e.contains("Biblio/P-LAB")),
        "{:?}",
        m.etat().erreurs
    );
    // les deux cartes : un bouton choisit la source du moniteur couleur
    m.manifeste_basculer_peripherique(apple1_rdk::BOUTON_GEN2);
    assert_eq!(m.image(Moniteur::Couleur).unwrap().largeur, 840);
    m.manifeste_basculer_peripherique(apple1_rdk::BOUTON_SOURCE);
    assert_eq!(m.image(Moniteur::Couleur).unwrap().largeur, 768);
}

#[test]
fn codetank_lu_dans_la_bibliotheque() {
    let dossier = dossier_neuf();
    let d = dossier.join("Biblio").join(apple1_rdk::DOSSIER_PLAB);
    std::fs::create_dir_all(&d).unwrap();
    let mut img = vec![0xEA; 16384];
    img[0] = 0x42;
    std::fs::write(d.join("essai.bin"), &img).unwrap();
    let mut m = machine_dans(dossier);
    m.manifeste_basculer_peripherique(apple1_rdk::BOUTON_PLAB);
    m.manifeste_basculer_peripherique(apple1_rdk::BOUTON_CODETANK);
    assert_eq!(m.dump_lire(0x4000), Some(0x42), "{:?}", m.etat().erreurs);
    m.manifeste_basculer_peripherique(apple1_rdk::BOUTON_CODETANK);
    assert!(m.coeur().board.config.codetank.is_none());
}

#[test]
fn art_ascii_de_la_bibliotheque() {
    let f = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../apple1-gui/ascii/pomme.txt");
    let p = Programme {
        nom: "pomme.txt".into(),
        chemin: Some(f.clone()),
        octets: std::fs::read(&f).unwrap(),
    };
    let mut m = machine();
    assert!(m.double_clic_charge(&p));
    m.jouer(&p).unwrap();
    assert!(m.jusqua_attente(50_000_000));
    let premiere = std::fs::read_to_string(&f)
        .unwrap()
        .lines()
        .find(|l| !l.trim().is_empty())
        .unwrap()
        .trim()
        .to_ascii_uppercase();
    assert!(m.texte_ecran().contains(&premiere), "{}", m.texte_ecran());
    // un texte ordinaire reste pour l'éditeur
    let t = Programme {
        nom: "notes.txt".into(),
        chemin: Some("notes.txt".into()),
        octets: b"Bonjour, voici mes notes sur le programme.\n".to_vec(),
    };
    assert!(!m.double_clic_charge(&t));
}

#[test]
fn memoire_rom_en_lecture_seule() {
    let mut m = machine();
    assert_eq!(m.dump_plage(), 0..=0xFFFF);
    assert_eq!(m.dump_lire(0xFF00), Some(0xD8));
    assert_eq!(
        m.dump_ecrire(0xFF00, 0),
        Err(ErreurPilote::LectureSeule(0xFF00))
    );
    m.dump_ecrire(0x0300, 0x42).unwrap();
    assert_eq!(m.debogueur_lire(0x0300), Some(0x42));
}

#[test]
fn debogueur_pas_a_pas() {
    let mut m = machine();
    m.injecter(&doc(
        Langage::Assembleur,
        "  .org $0300\n  LDA #$12\n  LDX #$34\n  JMP $0300\n",
    ))
    .unwrap();
    m.commande(CommandeExecution::Pause).unwrap();
    m.ecrire_registre("PC", 0x0300).unwrap();
    m.commande(CommandeExecution::Pas).unwrap();
    assert_eq!(m.registres()[0].valeur, 0x12);
    assert_eq!(m.registres()[4].valeur, 0x0302);
    m.commande(CommandeExecution::ExecuterJusqua(0x0304))
        .unwrap();
    assert_eq!(m.registres()[1].valeur, 0x34);
    assert_eq!(m.etat().marche, Marche::Pause);
    m.commande(CommandeExecution::Continuer).unwrap();
    assert_eq!(m.etat().marche, Marche::Marche);
    m.machine_avancer(Duration::from_millis(20));
}

#[test]
fn bibliotheque_vidage_woz_et_play() {
    let mut m = machine();
    let p = Programme {
        nom: "hello.txt".into(),
        chemin: Some(PathBuf::from("hello.txt")),
        octets: b"0300: A9 C1 20 EF FF 4C 1F FF\n".to_vec(),
    };
    // .txt = texte pour l'interface commune : on passe par l'extension .mon
    let p = Programme {
        nom: "hello.mon".into(),
        chemin: Some(PathBuf::from("hello.mon")),
        ..p
    };
    assert!(m.double_clic_charge(&p));
    m.charger(&p).unwrap();
    assert_eq!(m.dump_lire(0x0300), Some(0xA9));
    m.jouer(&p).unwrap();
    assert!(m.jusqua_attente(5_000_000));
    assert!(m.texte_ecran().contains("300R"), "{}", m.texte_ecran());
    assert!(m.texte_ecran().contains("0300: A9A"), "{}", m.texte_ecran());
}

#[test]
fn cassette_aci_aller_retour() {
    // écriture par la ROM de l'ACI, puis relecture sur une autre machine
    let mut m = machine();
    m.injecter(&doc(
        Langage::Assembleur,
        "  .org $0300\n  .byte 1,2,3,4,5,6,7,8,9,10,11,12,13,14,15,16\n",
    ))
    .unwrap();
    m.cassette_commande(CommandeCassette::Enregistrer, None).unwrap();
    m.taper("C100R\n0300.030FW\n");
    assert!(m.jusqua_attente(200_000_000));
    let ech = m.cassette_sortie();
    assert!(
        ech.len() > FREQUENCE_CASSETTE as usize,
        "signal trop court : {}",
        ech.len()
    );
    let mut b = machine();
    b.cassette_entree(&ech);
    b.taper("C100R\n0300.030FR\n");
    assert!(b.jusqua_attente(200_000_000));
    let lu: Vec<u8> = (0x300..0x310).map(|a| b.dump_lire(a).unwrap()).collect();
    assert_eq!(lu, (1..=16).collect::<Vec<u8>>(), "{}", b.texte_ecran());
}

#[test]
fn programmateur_prom_ecrit_l_image() {
    // sans fenêtre (pas de contexte egui) : image Intel HEX de $E000-$EFFF
    let dossier = dossier_neuf();
    let mut m = machine_dans(dossier.clone());
    m.manifeste_ouvrir_programmateur_prom();
    let f = dossier
        .join("Biblio")
        .join("PROM")
        .join("prom-E000-EFFF.hex");
    let t = std::fs::read_to_string(&f).expect("image Intel HEX");
    assert!(t.lines().all(|l| l.starts_with(':')), "{t}");
    assert!(t.trim_end().ends_with(":00000001FF"));
    let octets = apple1_rdk::prom::image_fichier(&f).unwrap();
    assert_eq!(octets.len(), 4096);
    assert_eq!(octets[0], m.dump_lire(0xE000).unwrap());
    // la fenêtre du programmateur (minipro) est ouverte, dessinée dès que
    // l'application a donné son contexte egui
    assert!(m.fenetres().prom.ouvert);
}

#[test]
fn basic_lancer_avec_la_copie_de_l_utilisateur() {
    // ne tourne que si une copie personnelle du BASIC est sur ce poste
    // (jamais dans le dépôt)
    use pilotes::rom_machine::{ModeRom, RomMachine};
    let Some(octets) =
        std::env::var_os(apple1_rdk::VARIABLE_BASIC).and_then(|f| std::fs::read(f).ok())
    else {
        return;
    };
    let mut m = machine();
    let (_, trouvee) = roms(&mut m, Some(octets));
    if m.rom_appliquer(ModeRom::RomReelle, &trouvee).is_err() || m.mode_rom() != ModeRom::RomReelle
    {
        return;
    }
    let r = m
        .editeur_lancer(&doc(
            Langage::Basic,
            "10 FOR I = 1 TO 3\n20 PRINT \"HELLO \"; I\n30 NEXT I\n40 END\n",
        ))
        .expect("lancer");
    assert!(r.contains("Integer BASIC") && r.contains("RUN"), "{r}");
    assert!(!m.g2_present());
    assert!(m.jusqua_attente(80_000_000));
    let t = m.texte_ecran();
    assert!(t.contains("HELLO 1") && t.contains("HELLO 3"), "{t}");
    assert!(
        m.debogueur_variables()
            .iter()
            .any(|v| v.nom == "I" && v.valeur == "4"),
        "{:?}",
        m.debogueur_variables()
    );
    ligne_en_cours(&mut m);
}

#[test]
fn exemples_du_paquet() {
    let racine = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../packaging/linux-2.0/Biblio");
    for (dossier, langage) in [
        ("BASIC", Langage::Basic),
        ("Assembleur", Langage::Assembleur),
    ] {
        for f in std::fs::read_dir(racine.join(dossier)).unwrap().flatten() {
            let texte = std::fs::read_to_string(f.path()).unwrap();
            let mut m = machine();
            let r = m.injecter(&DocumentEditeur {
                titre: f.file_name().to_string_lossy().into(),
                chemin: Some(f.path()),
                langage: langage.clone(),
                texte,
            });
            assert!(r.is_ok(), "{} : {r:?}", f.path().display());
        }
    }
    // la cassette d'exemple de la v1.0 se charge par la bibliothèque
    let wav = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../samples/hello.wav");
    let mut m = machine();
    let p = Programme {
        nom: "hello.wav".into(),
        chemin: Some(wav.clone()),
        octets: std::fs::read(&wav).unwrap(),
    };
    m.jouer(&p).unwrap();
    assert!(m.jusqua_attente(20_000_000));
    assert!(
        m.texte_ecran().contains("HELLO WORLD"),
        "{}",
        m.texte_ecran()
    );
}

#[test]
fn exemples_de_la_v1_copies_dans_le_paquet() {
    // construire-paquet.sh copie ces programmes de la v1.0 dans Biblio/
    let racine = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../docs/exemples");
    for (dossier, ext, langage) in [
        ("basic", "bas", Langage::Basic),
        ("asm", "s", Langage::Assembleur),
    ] {
        for f in std::fs::read_dir(racine.join(dossier)).unwrap().flatten() {
            if f.path().extension().and_then(|e| e.to_str()) != Some(ext) {
                continue;
            }
            let texte = std::fs::read_to_string(f.path()).unwrap();
            let mut m = machine();
            m.manifeste_basculer_peripherique(apple1_rdk::BOUTON_GEN2);
            let r = m.injecter(&DocumentEditeur {
                titre: f.file_name().to_string_lossy().into(),
                chemin: Some(f.path()),
                langage: langage.clone(),
                texte,
            });
            // erreur.bas : l'exemple d'erreur du manuel
            assert_eq!(
                r.is_ok(),
                f.file_name() != "erreur.bas",
                "{} : {r:?}",
                f.path().display()
            );
        }
    }
    let barres = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../samples/gen2-barres.txt");
    let p = Programme {
        nom: "gen2-barres.txt".into(),
        chemin: Some(barres.clone()),
        octets: std::fs::read(&barres).unwrap(),
    };
    let mut m = machine();
    assert!(m.double_clic_charge(&p));
    m.charger(&p).unwrap();
    assert_eq!(m.dump_lire(0x0C00), Some(0xAD));
    // livré en .woz dans le paquet 2.0 (rdk-apple1#17) : même chargement
    let woz = Programme {
        nom: "gen2-barres.woz".into(),
        chemin: Some(barres.with_extension("woz")),
        octets: p.octets.clone(),
    };
    let mut m = machine();
    assert!(m.double_clic_charge(&woz));
    m.charger(&woz).unwrap();
    assert_eq!(m.dump_lire(0x0C00), Some(0xAD));
}

#[test]
fn manifeste_0_1_5_formats_roms_configurations() {
    let m = machine();
    assert_eq!(m.manifeste_dossier_bibliotheque(), "Apple 1");
    let f = m.manifeste_formats();
    let woz = f.iter().find(|x| x.extension == "woz").expect(".woz");
    assert!(woz.lecture && woz.ecriture, ".woz en lecture et écriture");
    let txt = f.iter().find(|x| x.extension == "txt").expect(".txt");
    assert!(txt.lecture && !txt.ecriture, "ancien .txt en lecture seule");
    let roms = m.manifeste_roms();
    assert_eq!(roms.len(), 1);
    assert_eq!(roms[0].roms[0].fichier, "integer_basic.bin");
    assert!(!roms[0].roms[0].obligatoire);
    let c = m.manifeste_configurations();
    let noms: Vec<&str> = c.iter().map(|c| c.nom.as_str()).collect();
    assert_eq!(
        noms,
        // la première est celle du premier lancement (rdk-apple1#17, point 4)
        [
            "Apple 1 moniteur vert + couleur GEN2",
            "Apple 1 moniteur vert",
            "Apple 1 + P-LAB"
        ]
    );
    assert!(c[0].a(apple1_rdk::BOUTON_GEN2) && c[2].a(apple1_rdk::BOUTON_PLAB));
    assert!(!c[1].a(apple1_rdk::BOUTON_GEN2) && !c[1].a(apple1_rdk::BOUTON_PLAB));
    assert_eq!(
        m.phosphore_monochrome().map(|p| p.encre),
        Some([0x44, 0xFF, 0x66])
    );
}

fn programme_octets(nom: &str, octets: Vec<u8>) -> Programme {
    Programme {
        nom: nom.into(),
        chemin: Some(nom.into()),
        octets,
    }
}

#[test]
fn intel_hex_et_dump_communs() {
    let bloc = [BlocMemoire {
        adresse: 0x2000,
        octets: (1..=32).collect(),
    }];
    for (nom, contenu) in [
        ("essai.hex", formats::ecrire_intel_hex(&bloc)),
        ("essai.dump", formats::ecrire_dump(&bloc)),
        ("ancien.hex", "2000: 01 02 03 04 05 06 07 08\n".to_string()),
    ] {
        let mut m = machine();
        m.charger(&programme_octets(nom, contenu.into_bytes()))
            .unwrap_or_else(|e| panic!("{nom} : {e}"));
        assert_eq!(m.dump_lire(0x2000), Some(1), "{nom}");
        assert_eq!(m.dump_lire(0x2007), Some(8), "{nom}");
    }
}

#[test]
fn sauver_woz_hex_et_cassette() {
    let dossier = dossier_neuf();
    let mut m = machine_dans(dossier.clone());
    for (i, a) in (0x0300u32..0x0310).enumerate() {
        m.dump_ecrire(a, i as u8 + 1).unwrap();
    }
    for ext in ["woz", "hex", "dump", "wav"] {
        let f = dossier.join(format!("sauve.{ext}"));
        let r = m.sauver(&f, "0300.030F").unwrap();
        assert!(f.is_file(), "{r}");
        let mut b = machine();
        b.charger(&Programme {
            nom: format!("sauve.{ext}"),
            chemin: Some(f.clone()),
            octets: std::fs::read(&f).unwrap(),
        })
        .unwrap_or_else(|e| panic!("{ext} : {e}"));
        let lu: Vec<u8> = (0x300..0x310).map(|a| b.dump_lire(a).unwrap()).collect();
        assert_eq!(lu, (1..=16).collect::<Vec<u8>>(), "{ext}");
    }
    assert!(std::fs::read_to_string(dossier.join("sauve.woz"))
        .unwrap()
        .starts_with("0300:"));
    assert!(m.sauver(&dossier.join("x.woz"), "").is_err());
}

/// #18 : Sauver lit les plages comme l'ACI. `4A.FF` (que l'ACI lirait
/// $004A-$4AFF) est refusé sans rien écrire ; `004A.00FF` est accepté.
#[test]
fn sauver_refuse_une_plage_ambigue_pour_l_aci() {
    let dossier = dossier_neuf();
    let mut m = machine_dans(dossier.clone());
    let f = dossier.join("invalide.woz");
    let e = m.sauver(&f, "4A.FF").unwrap_err();
    assert!(e.contains("004A.00FF"), "{e}");
    assert!(!f.exists());
    let e = m.sauver(&f, "0300.03FF 4A.FF").unwrap_err();
    assert!(e.contains("004A.00FF"), "{e}");
    assert!(!f.exists());
    let r = m.sauver(&f, "004A.00FF").unwrap();
    assert!(r.contains("182"), "{r}");
    assert!(std::fs::read_to_string(&f).unwrap().starts_with("004A:"));
}

/// rdk-apple1#59 : la commande à taper sur le vrai Apple-1, comme la v1.0.
#[test]
fn commande_de_cassette() {
    use apple1_rdk::fenetres::commande_cassette;
    assert_eq!(commande_cassette("0300.03FF").unwrap(), "0300.03FFR");
    assert_eq!(
        commande_cassette("4a.00ff, C44.0FFF").unwrap(),
        "004A.00FFR 0C44.0FFFR"
    );
    assert_eq!(commande_cassette("  ").unwrap(), "");
    assert!(commande_cassette("4A.FF").unwrap_err().contains("004A.00FF"));
    assert!(commande_cassette("C44.FFF").is_err());
    assert!(commande_cassette("n'importe quoi").is_err());
}

/// rdk-apple1#59 : « Dernier programme » donne les plages du programme de
/// l'éditeur ou de la bibliothèque, pas celles du BASIC posé en `$E000` ; la
/// cassette sauvée avec elles se relit avec la commande affichée.
#[test]
fn plages_du_dernier_programme() {
    use apple1_rdk::fenetres::commande_cassette;
    let dossier = dossier_neuf();
    let mut m = machine_dans(dossier.clone());
    assert_eq!(m.plages_du_dernier_programme(), None);
    // assembleur
    m.editeur_lancer(&doc(Langage::Assembleur, " .org $0300\n LDA #$C1\n RTS\n"))
        .expect("lancer");
    assert_eq!(
        m.plages_du_dernier_programme().as_deref(),
        Some("0300.0302")
    );
    // bibliothèque
    m.charger(&programme_octets("a.woz", b"0400: 01 02 03 04\n".to_vec()))
        .unwrap();
    assert_eq!(
        m.plages_du_dernier_programme().as_deref(),
        Some("0400.0403")
    );
    // BASIC : mêmes plages que la v1.0, après l'exécution
    let source = "10 PRINT \"CASSETTE\"\n20 END\n";
    m.editeur_lancer(&doc(Langage::Basic, source))
        .expect("lancer");
    assert!(m.jusqua_attente(80_000_000));
    let l = apple1_core::intbasic::tokenize(source);
    let (lomem, himem) = apple1_core::intbasic::layout(l.size(), None);
    let image = apple1_core::intbasic::Image::build(&l.lines, lomem, himem).unwrap();
    let plages = m.plages_du_dernier_programme().expect("plages");
    let commande = commande_cassette(&plages).unwrap();
    assert_eq!(commande, image.aci_command());
    // la cassette, relue par la ROM de l'ACI avec cette commande
    let f = dossier.join("basic.wav");
    m.sauver(&f, &plages).unwrap();
    let mut b = machine();
    b.options_mut().cassette = true;
    b.jouer(&Programme {
        nom: "basic.wav".into(),
        chemin: Some(f.clone()),
        octets: std::fs::read(&f).unwrap(),
    })
    .unwrap();
    assert_eq!(b.plages_du_dernier_programme(), Some(plages));
    for _ in 0..2_000 {
        if !b.chargement_en_cours() {
            break;
        }
        b.machine_avancer(Duration::from_millis(50));
    }
    assert!(!b.chargement_en_cours(), "{}", b.texte_ecran());
    assert!(b.jusqua_attente(80_000_000));
    let t = b.texte_ecran();
    assert!(t.contains(&commande) && t.contains("\nCASSETTE"), "{t}");
}

#[test]
fn chargement_par_cassette_en_temps_reel() {
    let mut m = machine();
    m.options_mut().cassette = true;
    m.charger(&programme_octets(
        "petit.woz",
        b"0300: 01 02 03 04 05 06 07 08\n".to_vec(),
    ))
    .unwrap();
    assert!(m.chargement_en_cours());
    for _ in 0..600 {
        if !m.chargement_en_cours() {
            break;
        }
        m.machine_avancer(Duration::from_millis(50));
    }
    assert!(!m.chargement_en_cours(), "{}", m.texte_ecran());
    assert!(m.texte_ecran().contains("C100R"), "{}", m.texte_ecran());
    let lu: Vec<u8> = (0x300..0x308).map(|a| m.dump_lire(a).unwrap()).collect();
    assert_eq!(lu, (1..=8).collect::<Vec<u8>>(), "{}", m.texte_ecran());
}

/// Programme qui écrit `$5A` en `$0010` quand il est lancé.
const TEMOIN: [u8; 7] = [0xA9, 0x5A, 0x85, 0x10, 0x4C, 0x1F, 0xFF];

/// Lit `TEMOIN` par la cassette avec ⏹ à `arret` s puis ▶ après 21 s et
/// `pause_us` µs (le compteur de l'ACI tourne pendant l'arrêt : la reprise
/// dépend de cette durée à quelques dizaines de µs près) ; rend la mémoire,
/// le dernier message, et si le programme a été lancé.
fn arret_puis_lecture(arret: f64, pause_us: u64, bande_coupee: bool) -> (Vec<u8>, String, bool) {
    let mut m = machine();
    let p = programme_octets("temoin.woz", b"0300: A9 5A 85 10 4C 1F FF\n".to_vec());
    m.jouer_par_cassette(&p).unwrap();
    let position = |m: &mut MachineApple1| {
        let t = m.coeur().board.now_secs();
        m.coeur().board.player.as_ref().unwrap().position(t)
    };
    while position(&mut m) < arret {
        m.coeur_mut().run_cycles(100);
    }
    m.cassette_commande(CommandeCassette::Stop, None).unwrap();
    // plus de 20 s d'arrêt : le chargement attend, sans message d'échec
    for _ in 0..210 {
        m.machine_avancer(Duration::from_millis(100));
    }
    m.machine_avancer(Duration::from_micros(pause_us));
    assert!(m.chargement_en_cours(), "arrêt à {arret} s");
    if bande_coupee {
        m.coeur_mut().board.player.as_mut().unwrap().edges.pop();
        m.coeur_mut().board.player.as_mut().unwrap().edges.truncate(1000);
    }
    m.cassette_commande(CommandeCassette::Lecture, None).unwrap();
    for _ in 0..300 {
        if !m.chargement_en_cours() {
            break;
        }
        m.machine_avancer(Duration::from_millis(50));
    }
    assert!(!m.chargement_en_cours(), "arrêt à {arret} s");
    let message = m
        .etat()
        .complements
        .iter()
        .find(|c| c.0 == "Message")
        .map(|c| c.1.clone())
        .unwrap_or_default();
    for _ in 0..40 {
        m.machine_avancer(Duration::from_millis(50));
    }
    let lu = (0x300..0x307).map(|a| m.dump_lire(a).unwrap()).collect();
    (lu, message, m.dump_lire(0x10) == Some(0x5A))
}

/// #14 : ⏹ puis ▶ pendant un chargement ; le programme est lancé s'il est
/// bien en mémoire, sinon l'échec est signalé et rien n'est lancé.
#[test]
fn arret_puis_lecture_pendant_un_chargement() {
    let mut reussis = 0;
    for i in 0..10 {
        let arret = 3.0 + 0.6137 * i as f64;
        let (lu, message, lance) = arret_puis_lecture(arret, 1_370 * i, false);
        let bon = lu == TEMOIN;
        println!("arrêt à {arret:.2} s : {bon} {message}");
        assert_eq!(lance, bon, "arrêt à {arret} s : {message}");
        assert_eq!(message.contains("échoué"), !bon, "arrêt à {arret} s : {message}");
        reussis += bon as u32;
    }
    assert!(reussis >= 4, "{reussis} reprises réussies sur 10");
}

#[test]
fn chargement_echoue_apres_un_arret_signale_et_non_lance() {
    let (lu, message, lance) = arret_puis_lecture(5.0, 0, true);
    assert_ne!(lu, TEMOIN);
    assert!(message.contains("échoué"), "{message}");
    assert!(!lance);
}

#[test]
fn reset_pendant_l_arret_de_la_cassette_annule_le_chargement() {
    let mut m = machine();
    let p = programme_octets("temoin.woz", b"0300: A9 5A 85 10 4C 1F FF\n".to_vec());
    m.jouer_par_cassette(&p).unwrap();
    m.coeur_mut().run_cycles(5_000_000);
    m.cassette_commande(CommandeCassette::Stop, None).unwrap();
    assert!(m.chargement_en_cours());
    m.machine_reset();
    assert!(!m.chargement_en_cours());
}

#[test]
fn ram_etendue_pour_un_programme_haut() {
    let mut m = machine();
    let bloc = [BlocMemoire {
        adresse: 0x7000,
        octets: vec![0x60; 16],
    }];
    m.charger(&programme_octets(
        "haut.hex",
        formats::ecrire_intel_hex(&bloc).into_bytes(),
    ))
    .unwrap();
    assert_eq!(m.dump_lire(0x7000), Some(0x60));
    assert!(m.coeur().board.config.ram_kb >= 32);
}

#[test]
fn bouton_exemples_remplit_la_bibliotheque() {
    let dossier = dossier_neuf();
    let biblio = dossier.join("RDK librairies").join("Apple 1");
    let b = biblio.clone();
    let mut m = machine_dans(dossier).avec_bibliotheque(move || b.clone());
    m.manifeste_basculer_peripherique(apple1_rdk::BOUTON_EXEMPLES);
    assert!(biblio.join("Art ASCII").join("pomme.txt").is_file());
    assert_eq!(m.bibliotheque(), biblio);
}

/// v1.0 : état de la machine enregistré puis rechargé (menu 📸 État, .a1state).
#[test]
fn etat_de_la_machine_aller_retour() {
    let mut m = machine();
    assert_eq!(m.etat_extension().as_deref(), Some("a1state"));
    m.dump_ecrire(0x0300, 0x42).unwrap();
    taper(&mut m, "300\n");
    let o = m.etat_enregistrer("essai").unwrap();
    // l'état est celui de la v1.0 : lisible par apple1-core
    assert_eq!(apple1_core::state::peek_info(&o).unwrap().title, "essai");
    let mut n = machine();
    assert_eq!(n.dump_lire(0x0300), Some(0x00));
    let msg = n.etat_charger(&o).unwrap();
    assert!(msg.contains("essai"), "{msg}");
    assert_eq!(n.dump_lire(0x0300), Some(0x42));
    assert!(n.texte_ecran().contains("0300: 42"), "{}", n.texte_ecran());
    assert!(n.etat_charger(b"pas un etat").is_err());
}

/// v1.0 : réglages par programme (programs.json) appliqués par ▶ Play.
#[test]
fn reglages_par_programme_appliques() {
    use apple1_rdk::programmes;
    use apple1_rdk::v1::params::ProgParams;
    let d = dossier_neuf();
    let f = d.join("bonjour.bin");
    // LDA #'A' ; JSR ECHO ; JMP WOZMON
    let octets = vec![0xA9, 0xC1, 0x20, 0xEF, 0xFF, 0x4C, 0x1F, 0xFF];
    std::fs::write(&f, &octets).unwrap();
    // sans réglages : .bin en $0300
    let mut m = machine();
    let p = Programme {
        nom: "bonjour.bin".into(),
        chemin: Some(f.clone()),
        octets: octets.clone(),
    };
    m.charger(&p).unwrap();
    assert_eq!(m.dump_lire(0x0300), Some(0xA9));
    assert_eq!(m.dernier_chemin(), Some(f.as_path()));
    // réglages : chargé et lancé en $0800
    let r = ProgParams {
        ranges: "800.807".into(),
        load_addr: "800".into(),
        run_addr: "800".into(),
        run_cmd: "800R".into(),
        ..ProgParams::default()
    };
    programmes::enregistrer(&f, r).unwrap();
    let mut m = machine();
    m.jouer(&p).unwrap();
    assert_eq!(m.dump_lire(0x0800), Some(0xA9));
    assert!(m.jusqua_attente(5_000_000));
    assert!(m.texte_ecran().contains("800R"), "{}", m.texte_ecran());
    let _ = std::fs::remove_dir_all(&d);
}

/// v1.0 : « Tester le dernier build » lance un source assembleur du dépôt.
#[test]
fn lancer_un_source_assembleur() {
    let d = dossier_neuf();
    let f = d.join("essai.s");
    std::fs::write(
        &f,
        "        .org $0280\nDEBUT:  LDA #$C2\n        JSR $FFEF\n        JMP $FF1F\n",
    )
    .unwrap();
    let mut m = machine();
    let msg = m.lancer_fichier(&f).unwrap();
    assert!(msg.contains("280R"), "{msg}");
    assert_eq!(m.dump_lire(0x0280), Some(0xA9));
    assert!(m.jusqua_attente(5_000_000));
    assert!(m.texte_ecran().contains("280R"), "{}", m.texte_ecran());
    let _ = std::fs::remove_dir_all(&d);
}

/// Interface commune #115 : brancher ou débrancher la GEN2 ne déplace pas les
/// autres boutons ; les siens sont à la fin.
#[test]
fn boutons_de_la_gen2_a_la_fin() {
    for plab in [false, true] {
        let mut m = machine();
        let ids = |m: &MachineApple1| -> Vec<String> {
            m.manifeste_boutons_peripheriques().into_iter().map(|b| b.id).collect()
        };
        if m.options_mut().plab != plab {
            m.manifeste_basculer_peripherique(apple1_rdk::BOUTON_PLAB);
        }
        let sans = ids(&m);
        m.manifeste_basculer_peripherique(apple1_rdk::BOUTON_GEN2);
        let avec = ids(&m);
        assert!(avec.len() > sans.len(), "{avec:?}");
        assert_eq!(avec[..sans.len()], sans[..], "P-LAB {plab}");
        m.manifeste_basculer_peripherique(apple1_rdk::BOUTON_GEN2);
        assert_eq!(ids(&m), sans);
    }
}

/// Même règle pour la P-LAB : seuls les boutons propres à la GEN2, après les
/// siens, se décalent quand les deux cartes sont branchées.
#[test]
fn boutons_de_la_plab_a_la_fin() {
    let mut m = machine();
    let ids = |m: &MachineApple1| -> Vec<String> {
        m.manifeste_boutons_peripheriques().into_iter().map(|b| b.id).collect()
    };
    let communs = ids(&m);
    assert!(!m.options_mut().plab && !m.options_mut().gen2);
    m.manifeste_basculer_peripherique(apple1_rdk::BOUTON_PLAB);
    let plab = ids(&m);
    assert_eq!(plab[..communs.len()], communs[..]);
    assert_eq!(
        plab[communs.len()..],
        [apple1_rdk::BOUTON_PLAB_NMI, apple1_rdk::BOUTON_CODETANK]
    );
    m.manifeste_basculer_peripherique(apple1_rdk::BOUTON_GEN2);
    let deux = ids(&m);
    assert_eq!(deux[..plab.len()], plab[..]);
    m.manifeste_basculer_peripherique(apple1_rdk::BOUTON_PLAB);
    assert_eq!(ids(&m)[..communs.len()], communs[..]);
}

/// Interface commune #106 : la touche Maj de l'hôte arrive seule ; elle ne
/// doit pas changer le caractère tapé (chiffres d'un clavier français). Celle
/// du clavier dessiné reste rémanente.
#[test]
fn maj_de_l_hote_ne_change_pas_le_caractere() {
    let mut m = machine();
    let maj = ToucheHote {
        maj: true,
        ..touche("Maj", None)
    };
    m.touche_machine(&maj, true);
    m.touche_machine(&touche("1", Some('1')), true);
    m.touche_machine(&touche("1", Some('1')), false);
    m.touche_machine(&maj, false);
    m.touche_machine(&touche("Alt", None), true);
    m.touche_machine(&touche("Alt", None), false);
    m.jusqua_attente(200_000);
    m.touche_machine(&touche("Maj", None), true);
    m.touche_machine(&touche("Maj", None), false);
    m.touche_machine(&touche("1", Some('1')), true);
    m.jusqua_attente(200_000);
    assert!(m.texte_ecran().contains("1!"), "{}", m.texte_ecran());
}

/// 0.1.7 : les textes de la machine ont leur traduction (la langue
/// courante est globale : l'essai lit la table sans la changer, pour ne pas
/// gêner les essais qui tournent en même temps).
#[test]
fn textes_de_la_machine_traduits() {
    let m = machine();
    let t = apple1_rdk::i18n::table();
    let libelles: Vec<String> = m
        .manifeste_boutons_peripheriques()
        .into_iter()
        .map(|b| b.libelle)
        .collect();
    assert!(libelles.contains(&"Réglages".to_string()), "{libelles:?}");
    assert_eq!(t.dans(Langue::En, "Réglages"), "Settings");
    assert_eq!(t.dans(Langue::De, "Oscilloscope"), "Oszilloskop");
    for b in m.manifeste_boutons_peripheriques() {
        for l in rdk_pilotes::langue::TOUTES {
            // sigles et noms propres (GEN2, P-LAB, NMI, ASCII, 50 Hz, CodeTank, GitHub) : identiques
            let nom_propre = !b.libelle.chars().any(|c| c.is_lowercase())
                || ["50 Hz", "CodeTank", "GitHub"].contains(&b.libelle.as_str());
            assert!(
                t.traduit(l, &b.libelle) || nom_propre,
                "{:?} : {}",
                l,
                b.libelle
            );
        }
    }
}

/// rdk-apple1#17, point 1 : ▶ Lancer pose le programme comme la v1.0
/// (tokenisé, LOMEM/HIMEM d'après sa taille) au lieu de le taper dans 2 Ko.
#[test]
fn lancer_un_gros_basic_comme_la_v1() {
    let mut m = machine();
    // 220 lignes d'environ 40 octets : plus de 8 Ko, impossible en 8 Ko
    let mut texte = String::new();
    for i in 1..=220 {
        texte.push_str(&format!(
            "{} PRINT \"LIGNE NUMERO {} DU GROS PROGRAMME\";\n",
            i * 5,
            i
        ));
    }
    texte.push_str("2000 PRINT \"FIN DU PROGRAMME\"\n2010 END\n");
    let r = m
        .editeur_lancer(&doc(Langage::Basic, &texte))
        .expect("lancer");
    assert!(
        r.contains("HIMEM $3000") && r.contains("12 Ko") && r.contains("RUN"),
        "{r}"
    );
    // le terminal affiche à la vitesse de l'Apple 1 : on regarde le début
    m.jusqua_attente(20_000_000);
    let t = m.texte_ecran();
    assert!(
        t.contains("LIGNE NUMERO 1 DU GROS") && !t.contains("MEM FULL"),
        "{t}"
    );
}

/// rdk-apple1#17, point 2 : un document assembleur vide n'est pas lancé.
#[test]
fn assembleur_vide_refuse() {
    let mut m = machine();
    let e = m
        .editeur_lancer(&doc(Langage::Assembleur, "; rien\n"))
        .unwrap_err();
    assert!(e.to_string().contains("aucune instruction"), "{e}");
}

/// rdk-apple1#17 : description de la v1.0 dans la bibliothèque, signets du
/// Dump, étiquettes pour « Aller », identifiant stable et titre.
#[test]
fn reprises_de_la_v1() {
    let m = machine();
    let prog = |nom: &str, t: &str| Programme {
        nom: nom.into(),
        chemin: Some(PathBuf::from(nom)),
        octets: t.as_bytes().to_vec(),
    };
    assert_eq!(
        m.biblio_description(&prog("a.bas", "10 PRINT 1\n20 END\n"))
            .as_deref(),
        Some("Source BASIC · 2 lignes · lancer : RUN")
    );
    let d = m
        .biblio_description(&prog("h.woz", "0300: A9 C1 20 EF FF 60\n"))
        .unwrap();
    assert!(d.contains("0300.0305") && d.contains("300R"), "{d}");
    let a = m
        .biblio_description(&prog("x.asm", "  .org $0300\n  rts\n"))
        .unwrap();
    assert!(a.contains("0300.0300") && a.contains("300R"), "{a}");
    assert!(m.dump_signets().iter().any(|(n, a)| n == "ZP" && *a == 0));
    assert_eq!(m.desassembleur_symbole("reset"), Some(0xFF00));
    assert_eq!(m.machine_id(), "apple-1");
    assert!(!m.machine_titre_fenetre().contains("Original Sin"));
    assert!(m.manifeste_configurations()[0].a(rdk_pilotes::configuration::ids::MONITEUR_COULEUR));
}

/// rdk-apple1#17, point 3 : une copie du BASIC sous un autre nom est
/// signalée (faux BASIC : seulement la signature, jamais l'original).
#[test]
fn basic_mal_nomme_signale() {
    let d = dossier_neuf().join("ROM");
    std::fs::create_dir_all(&d).unwrap();
    assert_eq!(apple1_rdk::basic_sous_un_autre_nom(&d), None);
    std::fs::write(d.join("apple1basic.bin"), faux_basic()).unwrap();
    assert_eq!(
        apple1_rdk::basic_sous_un_autre_nom(&d).as_deref(),
        Some("apple1basic.bin")
    );
}

/// rdk-apple1#32 : Ctrl+D (clavier du PC) puis RETURN sort d'AUTO.
#[test]
fn basic_g2_ctrl_d_sort_d_auto() {
    let mut m = machine();
    m.injecter(&doc(Langage::Basic, "10 PRINT \"OK\"\n"))
        .expect("injecter");
    assert!(m.jusqua_attente(30_000_000));
    m.taper("AUTO 100\nPRINT 1\n");
    assert!(m.jusqua_attente(30_000_000));
    let ctrl_d = ToucheHote {
        nom: "D".into(),
        caractere: Some('d'),
        ctrl: true,
        ..ToucheHote::default()
    };
    m.touche_machine(&ctrl_d, true);
    m.touche_machine(&ctrl_d, false);
    m.taper("\nLIST\n");
    assert!(m.jusqua_attente(30_000_000));
    let t = m.texte_ecran();
    assert!(t.contains("100 PRINT 1") && !t.contains("SYNTAX ERR"), "{t}");
}

/// rdk-apple1#10 : un source enregistré par le Bloc-notes en « UTF-8 avec
/// BOM » se lance comme les autres, et la vérification ne le refuse pas.
#[test]
fn source_avec_bom_du_bloc_notes() {
    let mut m = machine();
    let basic = "\u{feff}10 PRINT 6*7\r\n20 END\r\n";
    let asm = "\u{feff}  .org $0300\r\n  LDA #$C1\r\n  JSR $FFEF\r\n  JMP $FF1F\r\n";
    for s in m.pilotes_syntaxe() {
        let texte = if s.commentaire() == Some("REM") {
            basic
        } else {
            asm
        };
        assert!(s.verifier(texte).is_empty(), "{}", s.nom());
    }
    m.editeur_lancer(&doc(Langage::Basic, basic)).unwrap();
    assert!(m.jusqua_attente(20_000_000));
    assert!(
        m.texte_ecran().lines().any(|l| l.trim() == "42"),
        "{}",
        m.texte_ecran()
    );
    m.editeur_lancer(&doc(Langage::Assembleur, asm)).unwrap();
}

/// rdk-apple1#11 : des commandes tapées ou collées d'un coup s'exécutent toutes.
#[test]
fn commandes_collees_toutes_executees() {
    let mut m = machine();
    // un premier listing charge le BASIC et laisse son invite
    m.editeur_lancer(&doc(Langage::Basic, "10 END\n")).unwrap();
    assert!(m.jusqua_attente(20_000_000), "{}", m.texte_ecran());
    m.taper("PRINT 3+4\rA=5\rPRINT A*2\r");
    assert!(m.jusqua_attente(20_000_000), "{}", m.texte_ecran());
    let e = m.texte_ecran();
    assert!(e.lines().any(|l| l.trim() == "7"), "{e}");
    assert!(e.lines().any(|l| l.trim() == "10"), "{e}");
}
