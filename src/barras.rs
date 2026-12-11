//! Códigos de barras: as barras de cada tipo, a partir dos dados.

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Tipo {
    UpcA,
    UpcE,
    Ean13,
    Ean8,
    Code39,
    Itf,
    Codabar,
    Code93,
    Code128,
    /// Um EAN-13 que começa com 978, e talvez um complemento de 5 dígitos. Só no ESC/Bema.
    Isbn,
    /// Só no ESC/Bema.
    Msi,
    /// Só no ESC/Bema.
    Plessey,
}

#[derive(Debug, PartialEq)]
pub struct Barras {
    /// As larguras, em pontos, começando por uma barra preta e alternando com os espaços.
    pub larguras: Vec<usize>,
    /// O que se escreve junto.
    pub legenda: String,
}

impl Barras {
    /// Com o módulo, a barra mais fina, desta largura. Dados que o tipo não aceita não geram nada.
    pub fn gerar(tipo: Tipo, dados: &[u8], modulo: usize) -> Option<Self> {
        let (barras, legenda) = match tipo {
            Tipo::UpcA => upc_a(dados),
            Tipo::UpcE => upc_e(dados),
            Tipo::Ean13 => ean13(dados),
            Tipo::Ean8 => ean8(dados),
            Tipo::Code39 => code39(dados),
            Tipo::Itf => itf(dados),
            Tipo::Codabar => codabar(dados),
            Tipo::Code93 => code93(dados),
            Tipo::Code128 => code128(dados),
            Tipo::Isbn => isbn(dados),
            Tipo::Msi => msi(dados),
            Tipo::Plessey => plessey(dados),
        }?;
        // Estes só têm barras finas e grossas. Os demais, de 1 a 4 módulos.
        let largas = matches!(tipo, Tipo::Code39 | Tipo::Itf | Tipo::Codabar);
        let largura = |n: u8| match n {
            2 if largas => (modulo * 5).div_ceil(2),
            n => modulo * usize::from(n),
        };
        Some(Barras {
            larguras: barras.into_iter().map(largura).collect(),
            legenda,
        })
    }
}

/// As larguras, em módulos, e a legenda.
type Codigo = Option<(Vec<u8>, String)>;

fn larguras(texto: &str) -> impl Iterator<Item = u8> {
    texto.bytes().map(|b| b - b'0')
}

fn texto(dados: &[u8]) -> String {
    dados.iter().map(|b| char::from(*b)).collect()
}

/// Dígitos em valor, e não em ASCII.
fn digitos(dados: &[u8]) -> Option<Vec<u8>> {
    let valor = |b: &u8| b.is_ascii_digit().then(|| b - b'0');
    dados.iter().map(valor).collect()
}

fn legenda_dos_digitos(digitos: &[u8]) -> String {
    digitos.iter().map(|d| char::from(d + b'0')).collect()
}

/// O dígito verificador de EAN e UPC.
fn verificador(digitos: &[u8]) -> u8 {
    let pesos = [3, 1].into_iter().cycle();
    let soma: u32 = digitos
        .iter()
        .rev()
        .zip(pesos)
        .map(|(d, peso)| u32::from(*d) * peso)
        .sum();
    ((10 - soma % 10) % 10) as u8
}

const EAN: [&str; 10] = [
    "3211", "2221", "2122", "1411", "1132", "1231", "1114", "1312", "1213", "3112",
];

/// Os dígitos da esquerda, invertidos onde a paridade tem `G`.
fn ean_esquerda(digitos: &[u8], paridade: &str) -> Vec<u8> {
    let mut barras = Vec::new();
    for (d, paridade) in digitos.iter().zip(paridade.chars()) {
        let mut digito: Vec<u8> = larguras(EAN[usize::from(*d)]).collect();
        if paridade == 'G' {
            digito.reverse();
        }
        barras.extend(digito);
    }
    barras
}

fn ean13(dados: &[u8]) -> Codigo {
    const PARIDADE: [&str; 10] = [
        "LLLLLL", "LLGLGG", "LLGGLG", "LLGGGL", "LGLLGG", "LGGLLG", "LGGGLL", "LGLGLG", "LGLGGL",
        "LGGLGL",
    ];
    let mut d = digitos(dados)?;
    match d.len() {
        12 => d.push(verificador(&d)),
        13 => {}
        _ => return None,
    }
    let mut barras = vec![1, 1, 1];
    barras.extend(ean_esquerda(&d[1..7], PARIDADE[usize::from(d[0])]));
    barras.extend([1, 1, 1, 1, 1]);
    barras.extend(ean_esquerda(&d[7..], "LLLLLL"));
    barras.extend([1, 1, 1]);
    Some((barras, legenda_dos_digitos(&d)))
}

fn ean8(dados: &[u8]) -> Codigo {
    let mut d = digitos(dados)?;
    match d.len() {
        7 => d.push(verificador(&d)),
        8 => {}
        _ => return None,
    }
    let mut barras = vec![1, 1, 1];
    barras.extend(ean_esquerda(&d[..4], "LLLL"));
    barras.extend([1, 1, 1, 1, 1]);
    barras.extend(ean_esquerda(&d[4..], "LLLL"));
    barras.extend([1, 1, 1]);
    Some((barras, legenda_dos_digitos(&d)))
}

/// É um EAN-13 que começa com zero.
fn upc_a(dados: &[u8]) -> Codigo {
    if !matches!(dados.len(), 11 | 12) {
        return None;
    }
    let (barras, legenda) = ean13(&[b"0", dados].concat())?;
    Some((barras, legenda[1..].to_string()))
}

/// Um UPC-A com os zeros do meio omitidos.
fn upc_e(dados: &[u8]) -> Codigo {
    const PARIDADE: [&str; 10] = [
        "GGGLLL", "GGLGLL", "GGLLGL", "GGLLLG", "GLGGLL", "GLLGGL", "GLLLGG", "GLGLGL", "GLGLLG",
        "GLLGLG",
    ];
    let d = digitos(dados)?;
    let curto = match d[..] {
        [_, _, _, _, _, _] => d.clone(),
        [0, ref curto @ ..] if matches!(d.len(), 7 | 8) => curto[..6].to_vec(),
        [0, a, b, c @ 0..=2, 0, 0, 0, 0, e, f, g, ..] => vec![a, b, e, f, g, c],
        [0, a, b, c, 0, 0, 0, 0, 0, f, g, ..] => vec![a, b, c, f, g, 3],
        [0, a, b, c, e, 0, 0, 0, 0, 0, g, ..] => vec![a, b, c, e, g, 4],
        [0, a, b, c, e, f, 0, 0, 0, 0, g @ 5..=9, ..] => vec![a, b, c, e, f, g],
        _ => return None,
    };
    if !matches!(d.len(), 6..=8 | 11 | 12) {
        return None;
    }
    let [a, b, c, e, f, g] = curto[..] else {
        return None;
    };
    let longo = match g {
        0..=2 => [0, a, b, g, 0, 0, 0, 0, c, e, f],
        3 => [0, a, b, c, 0, 0, 0, 0, 0, e, f],
        4 => [0, a, b, c, e, 0, 0, 0, 0, 0, f],
        _ => [0, a, b, c, e, f, 0, 0, 0, 0, g],
    };
    let verificador = match d[..] {
        [_, _, _, _, _, _, _, v] | [_, _, _, _, _, _, _, _, _, _, _, v] => v,
        _ => verificador(&longo),
    };
    let mut barras = vec![1, 1, 1];
    let paridade = PARIDADE[usize::from(verificador)];
    barras.extend(ean_esquerda(&curto, paridade));
    barras.extend([1, 1, 1, 1, 1, 1]);
    let legenda = [&[0][..], &curto, &[verificador]].concat();
    Some((barras, legenda_dos_digitos(&legenda)))
}

/// O número do livro, com hífens, o verificador dele e, depois de um espaço, um complemento de 5
/// dígitos: `1-56592-292-X 90000`. O verificador do ISBN não vai no código, que tem o do EAN.
fn isbn(dados: &[u8]) -> Codigo {
    let texto = str::from_utf8(dados).ok()?;
    let (numero, complemento) = match texto.split_once(' ') {
        Some((numero, complemento)) => (numero, Some(complemento)),
        None => (texto, None),
    };
    let numero: Vec<u8> = numero.bytes().filter(|b| *b != b'-').collect();
    let (digitos, verificador) = numero.split_at_checked(9)?;
    if !matches!(verificador, [] | [b'0'..=b'9' | b'X']) {
        return None;
    }
    let (mut barras, mut legenda) = ean13(&[b"978", digitos].concat())?;
    if let Some(complemento) = complemento {
        let complemento = digitos_do_complemento(complemento.as_bytes())?;
        // Afastado do EAN.
        barras.push(9);
        barras.extend(ean5(&complemento));
        legenda = format!("{legenda} {}", legenda_dos_digitos(&complemento));
    }
    Some((barras, legenda))
}

fn digitos_do_complemento(dados: &[u8]) -> Option<[u8; 5]> {
    digitos(dados)?.try_into().ok()
}

/// O complemento de 5 dígitos do EAN. A paridade de cada um esconde o verificador.
fn ean5(d: &[u8; 5]) -> Vec<u8> {
    const PARIDADE: [&str; 10] = [
        "GGLLL", "GLGLL", "GLLGL", "GLLLG", "LGGLL", "LLGGL", "LLLGG", "LGLGL", "LGLLG", "LLGLG",
    ];
    let soma = 3 * (d[0] + d[2] + d[4]) + 9 * (d[1] + d[3]);
    let paridade: Vec<char> = PARIDADE[usize::from(soma % 10)].chars().collect();
    let mut barras = vec![1, 1, 2];
    for (i, digito) in d.iter().enumerate() {
        if i > 0 {
            barras.extend([1, 1]);
        }
        barras.extend(ean_esquerda(&[*digito], &paridade[i].to_string()));
    }
    barras
}

/// Cada dígito tem 4 bits, do mais alto para o mais baixo. Termina num verificador de módulo 10.
fn msi(dados: &[u8]) -> Codigo {
    let mut d = digitos(dados)?;
    if d.is_empty() {
        return None;
    }
    // O de Luhn: dobra um sim, um não, a partir do último.
    let soma: u8 = d
        .iter()
        .rev()
        .enumerate()
        .map(|(i, d)| {
            if i % 2 == 0 {
                (d * 2) / 10 + (d * 2) % 10
            } else {
                *d
            }
        })
        .fold(0, |soma, d| (soma + d) % 10);
    d.push((10 - soma) % 10);
    let mut barras = vec![2, 1];
    for digito in &d {
        for bit in (0..4).rev() {
            barras.extend(if digito >> bit & 1 == 1 {
                [2, 1]
            } else {
                [1, 2]
            });
        }
    }
    barras.extend([1, 2, 1]);
    Some((barras, legenda_dos_digitos(&d)))
}

/// Dígitos hexadecimais, cada um com 4 bits do mais baixo para o mais alto, e 8 bits de
/// verificação. As larguras e a verificação são as da biblioteca Zint.
fn plessey(dados: &[u8]) -> Codigo {
    // Maiúsculas e minúsculas não se misturam.
    if dados.is_empty()
        || dados.iter().any(u8::is_ascii_lowercase) && dados.iter().any(u8::is_ascii_uppercase)
    {
        return None;
    }
    let valores: Option<Vec<u8>> = dados
        .iter()
        .map(|b| char::from(*b).to_digit(16).map(|v| v as u8))
        .collect();
    let mut bits: Vec<u8> = valores?
        .iter()
        .flat_map(|v| (0..4).map(move |bit| v >> bit & 1))
        .collect();
    let dados_em_bits = bits.len();
    bits.resize(dados_em_bits + 8, 0);
    let mut resto = bits.clone();
    for i in 0..dados_em_bits {
        if resto[i] == 1 {
            for (j, g) in [1, 1, 1, 1, 0, 1, 0, 0, 1].into_iter().enumerate() {
                resto[i + j] ^= g;
            }
        }
    }
    bits[dados_em_bits..].copy_from_slice(&resto[dados_em_bits..]);
    let mut barras: Vec<u8> = larguras("31311331").collect();
    barras.extend(
        bits.iter()
            .flat_map(|bit| if *bit == 1 { [3, 1] } else { [1, 3] }),
    );
    barras.extend(larguras("331311313"));
    Some((barras, texto(dados).to_ascii_uppercase()))
}

/// Junta os símbolos, com um espaço fino entre eles.
fn com_espacos<'a>(simbolos: impl Iterator<Item = &'a str>) -> Vec<u8> {
    let simbolos: Vec<Vec<u8>> = simbolos.map(|s| larguras(s).collect()).collect();
    simbolos.join(&1)
}

fn code39(dados: &[u8]) -> Codigo {
    const LETRAS: &str = "0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ-. $/+%*";
    const SIMBOLOS: [&str; 44] = [
        "111221211",
        "211211112",
        "112211112",
        "212211111",
        "111221112",
        "211221111",
        "112221111",
        "111211212",
        "211211211",
        "112211211",
        "211112112",
        "112112112",
        "212112111",
        "111122112",
        "211122111",
        "112122111",
        "111112212",
        "211112211",
        "112112211",
        "111122211",
        "211111122",
        "112111122",
        "212111121",
        "111121122",
        "211121121",
        "112121121",
        "111111222",
        "211111221",
        "112111221",
        "111121221",
        "221111112",
        "122111112",
        "222111111",
        "121121112",
        "221121111",
        "122121111",
        "121111212",
        "221111211",
        "122111211",
        "121212111",
        "121211121",
        "121112121",
        "111212121",
        "121121211",
    ];
    // O começo e o fim podem vir nos dados.
    let miolo = dados.strip_prefix(b"*").unwrap_or(dados);
    let miolo = miolo.strip_suffix(b"*").unwrap_or(miolo);
    if miolo.is_empty() || miolo.contains(&b'*') {
        return None;
    }
    let legenda = format!("*{}*", texto(miolo));
    let simbolos: Option<Vec<&str>> = legenda
        .chars()
        .map(|c| Some(SIMBOLOS[LETRAS.find(c)?]))
        .collect();
    Some((com_espacos(simbolos?.into_iter()), legenda))
}

fn itf(dados: &[u8]) -> Codigo {
    const SIMBOLOS: [&str; 10] = [
        "11221", "21112", "12112", "22111", "11212", "21211", "12211", "11122", "21121", "12121",
    ];
    let d = digitos(dados)?;
    // Vão aos pares, um nas barras e outro nos espaços. O que sobra se perde.
    let (pares, _) = d.as_chunks::<2>();
    if pares.is_empty() {
        return None;
    }
    let mut barras = vec![1, 1, 1, 1];
    for par in pares {
        let [pretas, brancas] = par.map(|d| larguras(SIMBOLOS[usize::from(d)]));
        barras.extend(pretas.zip(brancas).flat_map(|(p, b)| [p, b]));
    }
    barras.extend([2, 1, 1]);
    Some((barras, legenda_dos_digitos(pares.as_flattened())))
}

fn codabar(dados: &[u8]) -> Codigo {
    const LETRAS: &str = "0123456789-$:/.+ABCD";
    const SIMBOLOS: [&str; 20] = [
        "1111122", "1111221", "1112112", "2211111", "1121121", "2111121", "1211112", "1211211",
        "1221111", "2112111", "1112211", "1122111", "2111212", "2121112", "2121211", "1121212",
        "1122121", "1212112", "1112122", "1112221",
    ];
    let mut legenda = texto(dados).to_ascii_uppercase();
    let ponta = |c: Option<char>| c.is_some_and(|c| c.is_ascii_alphabetic());
    if !ponta(legenda.chars().next()) {
        legenda = format!("A{legenda}A");
    }
    let miolo = legenda.get(1..legenda.len().saturating_sub(1))?;
    if miolo.is_empty()
        || miolo.contains(char::is_alphabetic)
        || !ponta(legenda.chars().next_back())
    {
        return None;
    }
    let simbolos: Option<Vec<&str>> = legenda
        .chars()
        .map(|c| Some(SIMBOLOS[LETRAS.find(c)?]))
        .collect();
    Some((com_espacos(simbolos?.into_iter()), legenda))
}

fn code93(dados: &[u8]) -> Codigo {
    const LETRAS: &[u8] = b"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ-. $/+%";
    const SIMBOLOS: [&str; 48] = [
        "131112", "111213", "111312", "111411", "121113", "121212", "121311", "111114", "131211",
        "141111", "211113", "211212", "211311", "221112", "221211", "231111", "112113", "112212",
        "112311", "122112", "132111", "111123", "111222", "111321", "121122", "131121", "212112",
        "212211", "211122", "211221", "221121", "222111", "112122", "112221", "122121", "123111",
        "121131", "311112", "311211", "321111", "112131", "113121", "211131", "121221", "312111",
        "311121", "122211", "111141",
    ];
    const COMECO: usize = 47;
    // Os quatro símbolos que mudam o sentido da letra seguinte.
    let [cifrao, porcento, barra, mais] = [43, 44, 45, 46];
    let valor = |b: u8| LETRAS.iter().position(|l| *l == b);
    let mut valores = Vec::new();
    for &b in dados {
        if let Some(v) = valor(b) {
            valores.push(v);
            continue;
        }
        let (sentido, letra) = match b {
            0 => (porcento, b'U'),
            1..=26 => (cifrao, b'A' + b - 1),
            27..=31 => (porcento, b'A' + b - 27),
            b'!'..=b',' => (barra, b'A' + b - b'!'),
            b':' => (barra, b'Z'),
            b';'..=b'?' => (porcento, b'F' + b - b';'),
            b'@' => (porcento, b'V'),
            b'['..=b'_' => (porcento, b'K' + b - b'['),
            b'`' => (porcento, b'W'),
            b'a'..=b'z' => (mais, b'A' + b - b'a'),
            b'{'..=0x7F => (porcento, b'P' + b - b'{'),
            _ => return None,
        };
        valores.extend([sentido, valor(letra)?]);
    }
    if valores.is_empty() {
        return None;
    }
    // Dois verificadores, o segundo contando o primeiro.
    for ciclo in [20, 15] {
        let pesos = (1..=ciclo).cycle();
        let soma: usize = valores.iter().rev().zip(pesos).map(|(v, p)| v * p).sum();
        valores.push(soma % 47);
    }
    let mut barras = Vec::new();
    for v in [&[COMECO][..], &valores, &[COMECO]].concat() {
        barras.extend(larguras(SIMBOLOS[v]));
    }
    barras.push(1);
    Some((
        barras,
        texto(dados).replace(|c: char| c.is_ascii_control(), " "),
    ))
}

/// Os dados dizem em que conjunto (A, B ou C) está cada parte: `{B` muda para o B, por exemplo.
fn code128(dados: &[u8]) -> Codigo {
    const SIMBOLOS: [&str; 107] = [
        "212222", "222122", "222221", "121223", "121322", "131222", "122213", "122312", "132212",
        "221213", "221312", "231212", "112232", "122132", "122231", "113222", "123122", "123221",
        "223211", "221132", "221231", "213212", "223112", "312131", "311222", "321122", "321221",
        "312212", "322112", "322211", "212123", "212321", "232121", "111323", "131123", "131321",
        "112313", "132113", "132311", "211313", "231113", "231311", "112133", "112331", "132131",
        "113123", "113321", "133121", "313121", "211331", "231131", "213113", "213311", "213131",
        "311123", "311321", "331121", "312113", "312311", "332111", "314111", "221411", "431111",
        "111224", "111422", "121124", "121421", "141122", "141221", "112214", "112412", "122114",
        "122411", "142112", "142211", "241211", "221114", "413111", "241112", "134111", "111242",
        "121142", "121241", "114212", "124112", "124211", "411212", "421112", "421211", "212141",
        "214121", "412121", "111143", "111341", "131141", "114113", "114311", "411113", "411311",
        "113141", "114131", "311141", "411131", "211412", "211214", "211232", "2331112",
    ];
    const FIM: usize = 106;
    let na_letra = |conjunto, b: u8| match (conjunto, b) {
        (b'A', 0..=31) => Some(b + 64),
        (b'A', 32..=95) | (b'B', 32..=127) => Some(b - 32),
        (b'C', 0..=99) => Some(b),
        _ => None,
    };
    let [b'{', conjunto @ b'A'..=b'C', resto @ ..] = dados else {
        return None;
    };
    let mut conjunto = *conjunto;
    let mut valores = vec![103 + usize::from(conjunto - b'A')];
    let mut legenda = String::new();
    // Vale só para a próxima letra.
    let mut emprestado = None;
    let mut resto = resto.iter().copied();
    while let Some(b) = resto.next() {
        let especial = if b == b'{' { resto.next()? } else { b };
        let valor = match (b, especial) {
            (b'{', novo @ b'A'..=b'C') => {
                conjunto = novo;
                101 - (novo - b'A')
            }
            (b'{', b'S') if conjunto != b'C' => {
                emprestado = Some(if conjunto == b'A' { b'B' } else { b'A' });
                98
            }
            (b'{', b'1') => 102,
            (b'{', b'2') if conjunto != b'C' => 97,
            (b'{', b'3') if conjunto != b'C' => 96,
            (b'{', b'4') if conjunto != b'C' => 101 - (conjunto - b'A'),
            (b'{', outro) if outro != b'{' => return None,
            (_, letra) => {
                match conjunto {
                    b'C' => legenda.push_str(&format!("{letra:02}")),
                    _ if letra.is_ascii_graphic() => legenda.push(letra.into()),
                    _ => legenda.push(' '),
                }
                na_letra(emprestado.take().unwrap_or(conjunto), letra)?
            }
        };
        valores.push(valor.into());
    }
    if valores.len() == 1 {
        return None;
    }
    let pesos = [1].into_iter().chain(1..);
    let soma: usize = valores.iter().zip(pesos).map(|(v, p)| v * p).sum();
    valores.extend([soma % 103, FIM]);
    let barras = valores
        .iter()
        .flat_map(|v| larguras(SIMBOLOS[*v]))
        .collect();
    Some((barras, legenda))
}

#[cfg(test)]
mod tests {
    use super::*;
    use Tipo::*;

    /// As larguras em um texto, com módulo de 1 ponto.
    fn barras(tipo: Tipo, dados: &[u8]) -> Option<String> {
        let barras = Barras::gerar(tipo, dados, 1)?;
        Some(barras.larguras.iter().map(usize::to_string).collect())
    }

    fn legenda(tipo: Tipo, dados: &[u8]) -> Option<String> {
        Some(Barras::gerar(tipo, dados, 1)?.legenda)
    }

    #[test]
    fn calcula_o_digito_verificador() {
        let com = |tipo, dados: &str| legenda(tipo, dados.as_bytes()).unwrap();
        assert_eq!(com(Ean13, "789100031550"), "7891000315507");
        assert_eq!(com(Ean13, "7891000315507"), "7891000315507");
        assert_eq!(com(Ean8, "9638507"), "96385074");
        assert_eq!(com(UpcA, "03600029145"), "036000291452");
        for igual in [
            "425261",
            "0425261",
            "04252614",
            "04210000526",
            "042100005264",
        ] {
            assert_eq!(com(UpcE, igual), "04252614");
            assert_eq!(barras(UpcE, igual.as_bytes()), barras(UpcE, b"425261"));
        }
    }

    #[test]
    fn cada_tipo_tem_as_suas_barras() {
        assert_eq!(
            barras(Ean8, b"96385074").unwrap(),
            [
                "111", "3112", "1114", "1411", "1213", "11111", "1231", "3211", "1312", "1132",
                "111"
            ]
            .concat()
        );
        assert_eq!(
            barras(Itf, b"15").unwrap(),
            "1111".to_owned() + "3311131131" + "311"
        );
        assert_eq!(
            barras(Code128, b"{BA").unwrap(),
            ["211214", "111323", "131123", "2331112"].concat()
        );
        // As barras largas têm 2,5 vezes a largura das finas.
        let larguras = Barras::gerar(Code39, b"A", 2).unwrap().larguras;
        assert_eq!(larguras[..10], [2, 5, 2, 2, 5, 2, 5, 2, 2, 2]);
    }

    #[test]
    fn verificadores_e_conjuntos() {
        // Vinte letras: os pesos dos dois verificadores dão a volta.
        let code93 = [
            "111141",
            &"211113".repeat(20),
            "112122",
            "111222",
            "111141",
            "1",
        ];
        assert_eq!(barras(Code93, &[b'A'; 20]).unwrap(), code93.concat());
        // Começa no B, muda para o C e para o A. O verificador é 83.
        let code128 = [
            "211214", "111323", "113141", "222122", "311141", "111323", "114212", "2331112",
        ];
        let dados = b"{BA{C\x01{AA";
        assert_eq!(barras(Code128, dados).unwrap(), code128.concat());
    }

    #[test]
    fn tipos_do_esc_bema() {
        // O ISBN vira EAN-13 com 978 na frente, e o verificador muda.
        assert_eq!(legenda(Isbn, b"1-56592-292-X").unwrap(), "9781565922921");
        assert_eq!(barras(Isbn, b"156592292"), barras(Ean13, b"978156592292"));
        let com_complemento = barras(Isbn, b"1-56592-292-1 90000").unwrap();
        let ean = barras(Ean13, b"978156592292").unwrap();
        // Soma 27: paridade LGLGL. O espaço, o começo, 9 em L, 0 em G, 0 em L, 0 em G e 0 em L.
        let complemento = [
            "9", "112", "3112", "11", "1123", "11", "3211", "11", "1123", "11", "3211",
        ];
        assert_eq!(com_complemento, ean + &complemento.concat());
        assert_eq!(
            legenda(Isbn, b"1-56592-292-1 90000").unwrap(),
            "9781565922921 90000"
        );
        // O exemplo clássico do MSI: 1234567 tem verificador 4.
        assert_eq!(legenda(Msi, b"1234567").unwrap(), "12345674");
        let um = barras(Msi, b"1").unwrap();
        // Começo, 0001, verificador 8 (1000) e fim.
        assert_eq!(um, ["21", "12121221", "21121212", "121"].concat());
        // No Plessey, os bits de verificação zeram o resto da divisão.
        let plessey = barras(Plessey, b"12AB").unwrap();
        assert!(plessey.starts_with("31311331") && plessey.ends_with("331311313"));
        assert_eq!(plessey.len(), 8 + (16 + 8) * 2 + 9);
        assert_eq!(barras(Plessey, b"12ab"), Some(plessey));
    }

    #[test]
    fn recusa_dados_que_o_tipo_nao_aceita() {
        let recusados: [(Tipo, &[u8]); 21] = [
            (Ean13, b"12345"),
            (Ean13, b"78910003155A"),
            (Ean8, b""),
            (UpcA, b"1"),
            (UpcE, b"12345678901"),
            (UpcE, b"1"),
            (Code39, b"minusculas"),
            (Code39, b"A*B"),
            (Code39, b"*"),
            (Itf, b"1"),
            (Codabar, b"A"),
            (Codabar, b"A12"),
            (Code93, b"a\xE7\xE3o"),
            (Code128, b"sem conjunto"),
            (Code128, b"{B"),
            (Code128, b"{C\x64"),
            (Isbn, b"12345678"),
            (Isbn, b"123456789-Y"),
            (Isbn, b"123456789 123"),
            (Msi, b"12A"),
            (Plessey, b"aB"),
        ];
        for (tipo, dados) in recusados {
            assert_eq!(barras(tipo, dados), None, "{tipo:?} {dados:?}");
        }
    }

    #[test]
    fn code128_muda_de_conjunto() {
        assert_eq!(legenda(Code128, b"{BNF-{C\x0C\x22{Bz").unwrap(), "NF-1234z");
        assert_eq!(legenda(Code128, b"{Ba{{b").unwrap(), "a{b");
        assert_eq!(
            legenda(Code128, b"{BA{Sa").map(|_| ()),
            None,
            "o A não tem minúsculas"
        );
        assert_eq!(legenda(Code128, b"{C{1\x01").unwrap(), "01");
    }

    #[test]
    fn dados_aleatorios_nao_derrubam() {
        let mut semente = 3u32;
        let mut sorteio = || {
            semente = semente.wrapping_mul(1_103_515_245).wrapping_add(12_345);
            (semente >> 16) as u8
        };
        let tipos = [
            UpcA, UpcE, Ean13, Ean8, Code39, Itf, Codabar, Code93, Code128, Isbn, Msi, Plessey,
        ];
        for i in 0..20_000 {
            let tamanho = sorteio() % 14;
            let so_digitos = sorteio() % 2 == 0;
            let mut dados: Vec<u8> = (0..tamanho)
                .map(|_| {
                    if so_digitos {
                        b'0' + sorteio() % 10
                    } else {
                        sorteio()
                    }
                })
                .collect();
            if sorteio() % 4 == 0 {
                dados.splice(0..0, [b'{', b'A' + sorteio() % 4]);
            }
            Barras::gerar(tipos[i % tipos.len()], &dados, 2);
        }
    }
}
