//! Ilustrações em pixel: cada letra é um pixel e duas linhas viram uma linha de `▀`.
//! `.` é transparente. 16 pixels de largura por 12 de altura (6 linhas na tela).

pub struct Art {
    pub rows: [&'static str; 12],
    pub ink: &'static [(char, (u8, u8, u8))],
}

pub const EXPLOIT: Art = Art {
    rows: [
        "...n........n...",
        "....n......n....",
        ".....nnnnnn.....",
        "..n.nrrrrrrn.n..",
        "...nrrkrrkrrn...",
        "....rrrrrrrr....",
        ".nnnrqrnnrqrnnn.",
        "....rrrnnrrr....",
        "...nrrqnnqrrn...",
        "..n.rrrnnrrr.n..",
        ".n...rrnnrr...n.",
        "......nnnn......",
    ],
    ink: &[
        ('n', (0x9c, 0x3a, 0x52)),
        ('r', (0xf0, 0x56, 0x6e)),
        ('q', (0xff, 0xb3, 0xbf)),
        ('k', (0xff, 0xff, 0xff)),
    ],
};
pub const AUXILIARY: Art = Art {
    rows: [
        ".....cccccc.....",
        "...ccddddddcc...",
        "..cddddgddddwc..",
        ".cdddddgdddwddc.",
        ".cdddddgddwdddc.",
        "cddddddgdwdddddc",
        "cdggggggggggggdc",
        ".cdddddgddddddc.",
        ".cddwddgddddddc.",
        "..cddddgddwddc..",
        "...ccddddddcc...",
        ".....cccccc.....",
    ],
    ink: &[
        ('c', (0x4f, 0xb8, 0xab)),
        ('d', (0x12, 0x3b, 0x3a)),
        ('g', (0x2b, 0x7a, 0x74)),
        ('w', (0xd4, 0xff, 0x9a)),
    ],
};
pub const POST: Art = Art {
    rows: [
        "bbbbbbbbbbbbbbbb",
        "brbybgbbbbbbbbbb",
        "bddddddddddddddb",
        "bdgddddddddddddb",
        "bddgdddddddddddb",
        "bdddgddddddddddb",
        "bddgdddddddddddb",
        "bdgddwwwwddddddb",
        "bddddddddddddddb",
        "bddddddddddddddb",
        "bbbbbbbbbbbbbbbb",
        "................",
    ],
    ink: &[
        ('b', (0x8c, 0x7a, 0x96)),
        ('r', (0xf0, 0x56, 0x6e)),
        ('y', (0xf2, 0xc7, 0x5c)),
        ('g', (0xa5, 0xd7, 0x6e)),
        ('d', (0x14, 0x0d, 0x18)),
        ('w', (0xf6, 0xea, 0xf0)),
    ],
};
pub const PAYLOAD: Art = Art {
    rows: [
        "..llllllllllll..",
        ".lllllyyyylllll.",
        "llllllyyyyllllll",
        "mmmmmmmmmmmmmmmm",
        "oooooozzzzoooooo",
        "oooooozzzzoooooo",
        "oooooooooooooooo",
        "ooowwwoooooooooo",
        "ooowwwowwwwooooo",
        "oooooooooooooooo",
        "mmmmmmmmmmmmmmmm",
        "................",
    ],
    ink: &[
        ('l', (0xe0, 0xb0, 0x70)),
        ('y', (0xff, 0xf0, 0xc4)),
        ('m', (0x8a, 0x5a, 0x2c)),
        ('o', (0xc9, 0x8d, 0x4c)),
        ('z', (0xf3, 0xdc, 0xa4)),
        ('w', (0x6b, 0x43, 0x1f)),
    ],
};
pub const ENCODER: Art = Art {
    rows: [
        ".....ssssss.....",
        "....ss....ss....",
        "....ss....ss....",
        "....ss....ss....",
        "..yyyyyyyyyyyy..",
        "..ylllllllllyo..",
        "..yyyyykkyyyyo..",
        "..yyyykkkkyyyo..",
        "..yyyyykkyyyyo..",
        "..yyyyykkyyyyo..",
        "..yyyyyyyyyyyo..",
        "..oooooooooooo..",
    ],
    ink: &[
        ('s', (0xb9, 0xc2, 0xcf)),
        ('y', (0xf2, 0xc7, 0x5c)),
        ('l', (0xff, 0xe9, 0xa8)),
        ('o', (0xb9, 0x8a, 0x2c)),
        ('k', (0x4a, 0x35, 0x10)),
    ],
};
pub const EVASION: Art = Art {
    rows: [
        ".....wwwwww.....",
        "...wwwwwwwwww...",
        "..wwwwwwwwwwwv..",
        "..wwkkwwwkkwwv..",
        "..wwkkwwwkkwwv..",
        "..wwwwwwwwwwwv..",
        "..wwwwwwwwwwwv..",
        "..wwwwwwwwwwwv..",
        "..wwwwwwwwwwwv..",
        "..wwwwwwwwwwwv..",
        "..ww.www.www.v..",
        "................",
    ],
    ink: &[
        ('w', (0xe4, 0xdc, 0xee)),
        ('v', (0xa8, 0x99, 0xbb)),
        ('k', (0x2a, 0x1c, 0x33)),
    ],
};
pub const WINDOWS: Art = Art {
    rows: [
        "ffffffffffffffff",
        "fssssssssssssssf",
        "fsssaaaxxaaasssf",
        "fsssaaaxxaaasssf",
        "fssssssssssssssf",
        "fsssaaaxxaaasssf",
        "fsssaaaxxaaasssf",
        "fssssssssssssssf",
        "ffffffffffffffff",
        "......hhhh......",
        "....hhhhhhhh....",
        "................",
    ],
    ink: &[
        ('f', (0x85, 0x92, 0xa3)),
        ('h', (0x67, 0x73, 0x8a)),
        ('s', (0x17, 0x3a, 0x63)),
        ('a', (0x6c, 0xb8, 0xf5)),
        ('x', (0x17, 0x3a, 0x63)),
    ],
};
pub const SERVER: Art = Art {
    rows: [
        "..ffffffffffff..",
        "..fddddddddddf..",
        "..fdgdyddllldf..",
        "..fddddddddddf..",
        "..ffffffffffff..",
        "..fddddddddddf..",
        "..fdgdgddllldf..",
        "..fddddddddddf..",
        "..ffffffffffff..",
        "..fdgdyddllldf..",
        "..ffffffffffff..",
        "................",
    ],
    ink: &[
        ('f', (0x85, 0x92, 0xa3)),
        ('d', (0x1f, 0x28, 0x36)),
        ('g', (0xa5, 0xd7, 0x6e)),
        ('y', (0xf2, 0xc7, 0x5c)),
        ('l', (0x5c, 0x6a, 0x80)),
    ],
};
pub const SELF_PC: Art = Art {
    rows: [
        "ffffffffffffffff",
        "fddddddddddddddf",
        "fdgddddddddddddf",
        "fddgdddddddddddf",
        "fdddgddddddddddf",
        "fddgdddddddddddf",
        "fdgddggggddddddf",
        "fddddddddddddddf",
        "ffffffffffffffff",
        "......hhhh......",
        "....hhhhhhhh....",
        "................",
    ],
    ink: &[
        ('f', (0xff, 0x8f, 0x70)),
        ('h', (0xb5, 0x5f, 0x48)),
        ('d', (0x1d, 0x10, 0x14)),
        ('g', (0xff, 0xd2, 0x7a)),
    ],
};
/// Ícones do menu, na ordem de `Sec::ALL`: 10 por 8 pixels (10x4 na tela). As letras
/// são papéis do tema: `a` cor do grupo, `b` sombra, `w` texto, `d` fundo, `s` verde,
/// `y` destaque, `r` vermelho.
pub const MENU: [[&str; 8]; 9] = [
    // Início: casa
    [
        "....aa....",
        "...aaaa...",
        "..aaaaaa..",
        ".aaaaaaaa.",
        "..wwwwww..",
        "..wyywbw..",
        "..wyywbw..",
        "..wwwwbw..",
    ],
    // Busca: lupa
    [
        "..aaaa....",
        ".a....a...",
        "a..ww..a..",
        "a.w....a..",
        ".a....a...",
        "..aaaab...",
        ".......bb.",
        "........bb",
    ],
    // Favoritos: estrela
    [
        "....aa....",
        "...aaaa...",
        "aaaaaaaaaa",
        ".aawaaaaa.",
        "..aaaaaa..",
        "..aaaaaa..",
        ".aaa..aaa.",
        ".a......a.",
    ],
    // Alvos: mira
    [
        "....aa....",
        "..aaaaaa..",
        ".aa....aa.",
        "aa..rr..aa",
        "aa..rr..aa",
        ".aa....aa.",
        "..aaaaaa..",
        "....aa....",
    ],
    // Usar: raio
    [
        ".....aaa..",
        "....aaa...",
        "...aaa....",
        "..aaaaaa..",
        ".....aaa..",
        "....aaa...",
        "...aa.....",
        "..a.......",
    ],
    // Scripts: folha escrita
    [
        ".aaaaaa...",
        ".awwwwaa..",
        ".awbbwwa..",
        ".awwwwwa..",
        ".awbbbwa..",
        ".awwwwwa..",
        ".awbbwwa..",
        ".aaaaaaa..",
    ],
    // Jobs: barras de andamento
    [
        "aaaaaaaaaa",
        "assssssdda",
        "aaaaaaaaaa",
        "..........",
        "aaaaaaaaaa",
        "ayyyddddda",
        "aaaaaaaaaa",
        "..........",
    ],
    // Sessões: duas máquinas ligadas
    [
        "aaaaa.....",
        "adsda.....",
        "aaaaa.....",
        "..b.......",
        "..bbbbbb..",
        ".....aaaaa",
        ".....adsda",
        ".....aaaaa",
    ],
    // Console: terminal
    [
        "aaaaaaaaaa",
        "adddddddda",
        "adsdddddda",
        "addsddddda",
        "adsddwwwda",
        "adddddddda",
        "aaaaaaaaaa",
        "..........",
    ],
];

/// Letras do logo: 6 linhas de pixels, `1` aceso.
pub fn glyph(c: char) -> [&'static str; 6] {
    match c {
        'M' => ["10001", "11011", "10101", "10001", "10001", "00000"],
        'S' => ["0111", "1000", "0110", "0001", "1110", "0000"],
        'F' => ["1111", "1000", "1110", "1000", "1000", "0000"],
        'C' => ["0111", "1000", "1000", "1000", "0111", "0000"],
        'O' => ["0110", "1001", "1001", "1001", "0110", "0000"],
        'P' => ["1110", "1001", "1110", "1000", "1000", "0000"],
        'E' => ["1111", "1000", "1110", "1000", "1111", "0000"],
        _ => [""; 6],
    }
}

/// Ícone de cada tipo de módulo.
pub fn of_type(mtype: &str) -> &'static Art {
    match mtype {
        "exploit" => &EXPLOIT,
        "auxiliary" => &AUXILIARY,
        "post" => &POST,
        "payload" => &PAYLOAD,
        "evasion" => &EVASION,
        _ => &ENCODER,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn menu_icons_are_10_wide_and_known() {
        for r in MENU.iter().flatten() {
            assert_eq!(r.len(), 10, "{r}");
            assert!(r.chars().all(|c| ".abwdsyr".contains(c)), "{r}");
        }
    }

    #[test]
    fn every_pixel_has_ink() {
        for a in [
            &EXPLOIT, &AUXILIARY, &POST, &PAYLOAD, &ENCODER, &EVASION, &WINDOWS, &SERVER, &SELF_PC,
        ] {
            for r in a.rows {
                assert_eq!(r.len(), 16);
                assert!(
                    r.chars()
                        .all(|c| c == '.' || a.ink.iter().any(|i| i.0 == c))
                );
            }
        }
    }
}
