//! Rank do MSF: número → nome e ordem. A cor fica no tema (ui::theme).

/// Nome do rank como o msfconsole mostra.
pub fn rank_name(r: i64) -> &'static str {
    match r {
        600 => "excellent",
        500 => "great",
        400 => "good",
        300 => "normal",
        200 => "average",
        100 => "low",
        _ => "manual",
    }
}

/// Explicação em pt-BR do que o rank diz na prática.
pub fn rank_help(r: i64) -> &'static str {
    match r {
        600 => "Não trava o alvo e quase sempre funciona.",
        500 => "Funciona na maioria dos alvos, baixo risco de travar.",
        400 => "Bom, com um payload ou alvo padrão razoável.",
        300 => "Comum: funciona, mas depende do alvo.",
        200 => "Pode falhar ou depender de condições específicas.",
        100 => "Pouco confiável; pode travar o alvo.",
        _ => "Manual: exige ajuste e pode ser destrutivo.",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names() {
        assert_eq!(rank_name(600), "excellent");
        assert_eq!(rank_name(0), "manual");
        assert_eq!(rank_name(300), "normal");
    }
}
