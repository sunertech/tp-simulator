//! Códigos de página: que letra cada byte de 80 a FF significa.

pub const PC437: &str = "ÇüéâäàåçêëèïîìÄÅÉæÆôöòûùÿÖÜ¢£¥₧ƒáíóúñÑªº¿⌐¬½¼¡«»░▒▓│┤╡╢╖╕╣║╗╝╜╛┐└┴┬├─┼╞╟╚╔╩╦╠═╬╧╨╤╥╙╘╒╓╫╪┘┌█▄▌▐▀αßΓπΣσµτΦΘΩδ∞φε∩≡±≥≤⌠⌡÷≈°∙·√ⁿ²■\u{A0}";
pub const PC850: &str = "ÇüéâäàåçêëèïîìÄÅÉæÆôöòûùÿÖÜø£Ø×ƒáíóúñÑªº¿®¬½¼¡«»░▒▓│┤ÁÂÀ©╣║╗╝¢¥┐└┴┬├─┼ãÃ╚╔╩╦╠═╬¤ðÐÊËÈıÍÎÏ┘┌█▄¦Ì▀ÓßÔÒõÕµþÞÚÛÙýÝ¯´\u{AD}±‗¾¶§÷¸°¨·¹³²■\u{A0}";
pub const PC860: &str = "ÇüéâãàÁçêÊèÍÔìÃÂÉÀÈôõòÚùÌÕÜ¢£Ù₧ÓáíóúñÑªº¿Ò¬½¼¡«»░▒▓│┤╡╢╖╕╣║╗╝╜╛┐└┴┬├─┼╞╟╚╔╩╦╠═╬╧╨╤╥╙╘╒╓╫╪┘┌█▄▌▐▀αßΓπΣσµτΦΘΩδ∞φε∩≡±≥≤⌠⌡÷≈°∙·√ⁿ²■\u{A0}";
pub const PC863: &str = "ÇüéâÂà¶çêëèïî‗À§ÉÈÊôËÏûù¤ÔÜ¢£ÙÛƒ¦´óú¨¸³¯Î⌐¬½¼¾«»░▒▓│┤╡╢╖╕╣║╗╝╜╛┐└┴┬├─┼╞╟╚╔╩╦╠═╬╧╨╤╥╙╘╒╓╫╪┘┌█▄▌▐▀αßΓπΣσµτΦΘΩδ∞φε∩≡±≥≤⌠⌡÷≈°∙·√ⁿ²■\u{A0}";
pub const PC865: &str = "ÇüéâäàåçêëèïîìÄÅÉæÆôöòûùÿÖÜø£Ø₧ƒáíóúñÑªº¿⌐¬½¼¡«¤░▒▓│┤╡╢╖╕╣║╗╝╜╛┐└┴┬├─┼╞╟╚╔╩╦╠═╬╧╨╤╥╙╘╒╓╫╪┘┌█▄▌▐▀αßΓπΣσµτΦΘΩδ∞φε∩≡±≥≤⌠⌡÷≈°∙·√ⁿ²■\u{A0}";
pub const WPC1252: &str = "€ ‚ƒ„…†‡ˆ‰Š‹Œ Ž  ‘’“”•–—˜™š›œ žŸ\u{A0}¡¢£¤¥¦§¨©ª«¬\u{AD}®¯°±²³´µ¶·¸¹º»¼½¾¿ÀÁÂÃÄÅÆÇÈÉÊËÌÍÎÏÐÑÒÓÔÕÖ×ØÙÚÛÜÝÞßàáâãäåæçèéêëìíîïðñòóôõö÷øùúûüýþÿ";
pub const PC852: &str = "ÇüéâäůćçłëŐőîŹÄĆÉĹĺôöĽľŚśÖÜŤťŁ×čáíóúĄąŽžĘę¬źČş«»░▒▓│┤ÁÂĚŞ╣║╗╝Żż┐└┴┬├─┼Ăă╚╔╩╦╠═╬¤đĐĎËďŇÍÎě┘┌█▄ŢŮ▀ÓßÔŃńňŠšŔÚŕŰýÝţ´\u{AD}˝˛ˇ˘§÷¸°¨˙űŘř■\u{A0}";
pub const PC866: &str = "АБВГДЕЖЗИЙКЛМНОПРСТУФХЦЧШЩЪЫЬЭЮЯабвгдежзийклмноп░▒▓│┤╡╢╖╕╣║╗╝╜╛┐└┴┬├─┼╞╟╚╔╩╦╠═╬╧╨╤╥╙╘╒╓╫╪┘┌█▄▌▐▀рстуфхцчшщъыьэюяЁёЄєЇїЎў°∙·√№¤■\u{A0}";
pub const PC858: &str = "ÇüéâäàåçêëèïîìÄÅÉæÆôöòûùÿÖÜø£Ø×ƒáíóúñÑªº¿®¬½¼¡«»░▒▓│┤ÁÂÀ©╣║╗╝¢¥┐└┴┬├─┼ãÃ╚╔╩╦╠═╬¤ðÐÊËÈ€ÍÎÏ┘┌█▄¦Ì▀ÓßÔÒõÕµþÞÚÛÙýÝ¯´\u{AD}±‗¾¶§÷¸°¨·¹³²■\u{A0}";

/// Como os bytes do texto viram letras.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Pagina {
    /// Um byte por letra. Aqui estão as dos bytes 80 a FF.
    Tabela(&'static str),
    /// De um a quatro bytes por letra.
    Utf8,
}

/// As letras destes bytes. O começo de uma letra em UTF-8 que ainda não chegou inteira fica em
/// `pendente`, à espera do resto.
pub fn letras(pagina: Pagina, pendente: &mut Vec<u8>, bytes: &[u8]) -> Vec<char> {
    if let Pagina::Tabela(tabela) = pagina {
        return bytes.iter().map(|b| letra(tabela, *b)).collect();
    }
    pendente.extend_from_slice(bytes);
    let mut letras = Vec::new();
    let mut resto = &pendente[..];
    while !resto.is_empty() {
        let erro = match str::from_utf8(resto) {
            Ok(texto) => {
                letras.extend(texto.chars());
                resto = &[];
                break;
            }
            Err(erro) => erro,
        };
        let (valido, depois) = resto.split_at(erro.valid_up_to());
        letras.extend(str::from_utf8(valido).unwrap_or_default().chars());
        match erro.error_len() {
            // Bytes que não formam letra nenhuma.
            Some(n) => {
                letras.push('?');
                resto = &depois[n..];
            }
            None => {
                resto = depois;
                break;
            }
        }
    }
    *pendente = resto.to_vec();
    letras
}

/// A letra que o byte representa. Os que não imprimem nada viram espaço.
pub fn letra(pagina: &str, byte: u8) -> char {
    match byte {
        0x20..=0x7E => byte.into(),
        0x80.. => pagina.chars().nth((byte - 0x80).into()).unwrap_or(' '),
        _ => ' ',
    }
}

/// O byte que imprime a letra, ou nenhum, se a página não a tem.
pub fn byte(pagina: &str, letra: char) -> Option<u8> {
    if letra.is_ascii() {
        return u8::try_from(letra).ok();
    }
    let posicao = pagina.chars().position(|l| l == letra)?;
    u8::try_from(0x80 + posicao).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cada_pagina_tem_os_acentos_no_seu_lugar() {
        let texto =
            |pagina, bytes: &[u8]| -> String { bytes.iter().map(|b| letra(pagina, *b)).collect() };
        assert_eq!(texto(PC437, b"\x87\x82\xA4 ok"), "çéñ ok");
        assert_eq!(texto(PC850, b"a\x87\xC6o"), "ação");
        assert_eq!(texto(PC858, b"\xD5 a\x87\xC6o"), "€ ação");
        assert_eq!(texto(PC860, b"a\x87\x84o"), "ação");
        assert_eq!(texto(WPC1252, b"\x80 a\xE7\xE3o"), "€ ação");
        assert_eq!(texto(PC866, b"\x8F\xE0\xA8\xA2\xA5\xE2"), "Привет");
        assert_eq!(byte(PC858, 'ç'), Some(0x87));
        assert_eq!(byte(PC858, '€'), Some(0xD5));
        assert_eq!(byte(PC858, '\n'), Some(b'\n'));
        assert_eq!(byte(PC858, 'я'), None);
    }

    #[test]
    fn utf8_aceita_letras_divididas_entre_pacotes() {
        let mut pendente = Vec::new();
        let mut ler = |bytes: &[u8]| -> String {
            letras(Pagina::Utf8, &mut pendente, bytes)
                .into_iter()
                .collect()
        };
        assert_eq!(ler("ação €".as_bytes()), "ação €");
        let euro = "€".as_bytes();
        assert_eq!(ler(&[b"a", &euro[..1]].concat()), "a");
        assert_eq!(ler(&euro[1..2]), "");
        assert_eq!(ler(&[&euro[2..], b"b"].concat()), "€b");
        // O que não é UTF-8 vira interrogação, sem engolir o que vem depois.
        assert_eq!(ler(b"\xFFok\xC3("), "?ok?(");
        let tabela = letras(Pagina::Tabela(PC850), &mut Vec::new(), b"\x87");
        assert_eq!(tabela, ['ç']);
    }
}
