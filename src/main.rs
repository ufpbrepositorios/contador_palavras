use axum::{
    extract::{DefaultBodyLimit, Multipart},
    http::StatusCode,
    response::IntoResponse,
    routing::post,
    Router,
};
use quick_xml::events::Event;
use quick_xml::Reader;
use regex::Regex;
use std::collections::{HashMap, HashSet};
use std::fmt::Write as FmtWrite;
use std::fs::File;
use std::io::{self, BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use zip::ZipArchive;
use tower_http::limit::RequestBodyLimitLayer;

//const TAMANHO_BUFFER: usize = 64 * 1024;
const TAMANHO_BUFFER: usize = 100 * 1024 * 1024; //100Mb
const TOP_RANKING: usize = 30;

fn obter_porta() -> u16 {
    std::env::var("WORDCOUNTER_PORT")
        .ok()
        .and_then(|valor| valor.trim().parse::<u16>().ok())
        .unwrap_or(8000)
}
enum FormatoArquivo {
    Txt,
    Pdf,
    Odt,
    Docx,
}

fn stop_words() -> HashSet<&'static str> {
    [
        "uns", "umas", "aos", "das", "dos", "nas", "nos", "pelas", "pelos",
        "até", "com", "como", "contra", "desde", "entre", "mas", "nem", "para",
        "perante", "por", "que", "sem", "sob", "sobre", "trás",
        "ela", "elas", "ele", "eles", "lhe", "lhes", "meu", "meus", "minha",
        "minhas", "nós", "nosso", "nossa", "nossos", "nossas", "seu", "seus",
        "sua", "suas", "teu", "teus", "tua", "tuas", "você", "vocês", "vós",
        "vosso", "vossa", "vossos", "vossas", "dela", "delas", "dele", "deles",
        "esta", "estas", "este", "estes", "isto", "essa", "essas", "esse",
        "esses", "isso", "aquela", "aquelas", "aquele", "aqueles", "aquilo",
        "algo", "alguém", "algum", "alguma", "alguns", "algumas", "cada",
        "certo", "certa", "certos", "certas", "muito", "muita", "muitos",
        "muitas", "nada", "ninguém", "nenhum", "nenhuma", "outro", "outra",
        "outros", "outras", "pouco", "pouca", "poucos", "poucas", "qual",
        "quais", "qualquer", "quaisquer", "quanto", "quanta", "quantos",
        "quantas", "quem", "tanto", "tanta", "tantos", "tantas", "todo",
        "toda", "todos", "todas", "tudo", "vários", "várias",
        "ainda", "antes", "aqui", "assim", "bem", "depois", "então", "está",
        "estão", "estava", "estavam", "foi", "foram", "havia", "hoje", "logo",
        "mais", "menos", "mesmo", "mesma", "mesmos", "mesmas", "não", "num",
        "numa", "nunca", "onde", "ontem", "pode", "podem", "pois", "quando",
        "sempre", "ser", "será", "serão", "sido", "sim", "somos", "são",
        "também", "tão", "tem", "têm", "tinha", "tinham", "vai", "vão",
    ]
    .into_iter()
    .collect()
}

fn para_minusculas_no_buffer(origem: &str, destino: &mut String) {
    destino.clear();
    for ch in origem.chars() {
        for lower in ch.to_lowercase() {
            destino.push(lower);
        }
    }
}

fn processar_texto(
    texto: &str,
    re: &Regex,
    bloqueadas: &HashSet<&str>,
    frequencias: &mut HashMap<String, usize>,
) {
    for m in re.find_iter(texto) {
        let palavra = m.as_str();
        if !bloqueadas.contains(palavra) {
            *frequencias.entry(palavra.to_string()).or_insert(0) += 1;
        }
    }
}

fn contar_palavras_txt<R: BufRead>(
    mut leitor: R,
    re: &Regex,
    bloqueadas: &HashSet<&str>,
) -> io::Result<HashMap<String, usize>> {
    let mut linha = String::new();
    let mut linha_minuscula = String::new();
    let mut frequencias = HashMap::new();

    loop {
        linha.clear();
        if leitor.read_line(&mut linha)? == 0 {
            break;
        }
        para_minusculas_no_buffer(&linha, &mut linha_minuscula);
        processar_texto(&linha_minuscula, re, bloqueadas, &mut frequencias);
    }

    Ok(frequencias)
}

fn contar_palavras_pdf(
    caminho: &Path,
    re: &Regex,
    bloqueadas: &HashSet<&str>,
) -> Result<HashMap<String, usize>, String> {
    let texto_extraido = pdf_extract::extract_text(caminho)
        .map_err(|err| format!("Falha ao extrair texto do PDF: {}", err))?;

    let mut texto_minusculo = String::new();
    para_minusculas_no_buffer(&texto_extraido, &mut texto_minusculo);

    let mut frequencias = HashMap::new();
    processar_texto(&texto_minusculo, re, bloqueadas, &mut frequencias);
    Ok(frequencias)
}

fn extrair_texto_xml_zip(
    caminho: &Path,
    entrada_xml: &str,
    tags_quebra_bloco: &[&[u8]],
) -> Result<String, String> {
    let arquivo = File::open(caminho)
        .map_err(|err| format!("Erro ao abrir '{}': {}", caminho.display(), err))?;
    let mut zip = ZipArchive::new(arquivo)
        .map_err(|err| format!("Arquivo ZIP inválido: {}", err))?;

    let mut entrada = zip
        .by_name(entrada_xml)
        .map_err(|err| format!("Entrada '{}' não encontrada: {}", entrada_xml, err))?;

    let mut xml_bytes = Vec::new();
    entrada
        .read_to_end(&mut xml_bytes)
        .map_err(|err| format!("Erro ao ler '{}': {}", entrada_xml, err))?;

    let mut leitor = Reader::from_reader(&xml_bytes[..]);
    leitor.config_mut().trim_text(false);

    let mut buf = Vec::new();
    let mut saida = String::new();

    loop {
        match leitor.read_event_into(&mut buf) {
            Ok(Event::Start(e)) | Ok(Event::Empty(e)) => {
                let nome = e.local_name();
                if tags_quebra_bloco.iter().any(|tag| nome.as_ref() == *tag) && !saida.ends_with(' ') {
                    saida.push(' ');
                }
            }
            Ok(Event::Text(e)) => {
                let texto = e
                    .unescape()
                    .map_err(|err| format!("Erro ao decodificar XML: {}", err))?;
                saida.push_str(&texto);
            }
            Ok(Event::End(e)) => {
                let nome = e.local_name();
                if tags_quebra_bloco.iter().any(|tag| nome.as_ref() == *tag) && !saida.ends_with(' ') {
                    saida.push(' ');
                }
            }
            Ok(Event::Eof) => break,
            Err(err) => return Err(format!("Erro ao analisar XML: {}", err)),
            _ => {}
        }
        buf.clear();
    }

    Ok(saida)
}

fn contar_palavras_odt(
    caminho: &Path,
    re: &Regex,
    bloqueadas: &HashSet<&str>,
) -> Result<HashMap<String, usize>, String> {
    let tags_bloco: &[&[u8]] = &[b"p", b"h", b"tab", b"line-break", b"s"];
    let texto_extraido = extrair_texto_xml_zip(caminho, "content.xml", tags_bloco)?;

    let mut texto_minusculo = String::new();
    para_minusculas_no_buffer(&texto_extraido, &mut texto_minusculo);

    let mut frequencias = HashMap::new();
    processar_texto(&texto_minusculo, re, bloqueadas, &mut frequencias);
    Ok(frequencias)
}

fn contar_palavras_docx(
    caminho: &Path,
    re: &Regex,
    bloqueadas: &HashSet<&str>,
) -> Result<HashMap<String, usize>, String> {
    let tags_bloco: &[&[u8]] = &[b"p", b"br", b"tab"];
    let texto_extraido = extrair_texto_xml_zip(caminho, "word/document.xml", tags_bloco)?;

    let mut texto_minusculo = String::new();
    para_minusculas_no_buffer(&texto_extraido, &mut texto_minusculo);

    let mut frequencias = HashMap::new();
    processar_texto(&texto_minusculo, re, bloqueadas, &mut frequencias);
    Ok(frequencias)
}

fn detectar_formato(nome_arquivo: &str) -> Option<FormatoArquivo> {
    match Path::new(nome_arquivo)
        .extension()
        .and_then(|ext| ext.to_str())
        .map(|ext| ext.to_ascii_lowercase())
        .as_deref()
    {
        Some("txt") => Some(FormatoArquivo::Txt),
        Some("pdf") => Some(FormatoArquivo::Pdf),
        Some("odt") => Some(FormatoArquivo::Odt),
        Some("docx") => Some(FormatoArquivo::Docx),
        _ => None,
    }
}

fn gerar_relatorio(caminho: &Path, formato: FormatoArquivo) -> Result<String, String> {
    let bloqueadas = stop_words();
    let re = Regex::new(r"\p{L}{3,}").map_err(|e| format!("Regex inválido: {}", e))?;

    let frequencias = match formato {
        FormatoArquivo::Pdf => contar_palavras_pdf(caminho, &re, &bloqueadas)?,
        FormatoArquivo::Odt => contar_palavras_odt(caminho, &re, &bloqueadas)?,
        FormatoArquivo::Docx => contar_palavras_docx(caminho, &re, &bloqueadas)?,
        FormatoArquivo::Txt => {
            let arquivo = File::open(caminho)
                .map_err(|err| format!("Erro ao abrir arquivo: {}", err))?;
            let leitor = BufReader::with_capacity(TAMANHO_BUFFER, arquivo);
            contar_palavras_txt(leitor, &re, &bloqueadas)
                .map_err(|err| format!("Erro ao ler TXT: {}", err))?
        }
    };

    let total_ocorrencias: usize = frequencias.values().sum();
    let mut ranking: Vec<(String, usize)> = frequencias.into_iter().collect();
    ranking.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));

    let mut relatorio = String::new();
    writeln!(
        &mut relatorio,
        "Palavras únicas: {} | Total de ocorrências: {}\n",
        ranking.len(),
        total_ocorrencias
    )
    .unwrap();

    for (palavra, contagem) in ranking.into_iter().take(TOP_RANKING) {
        writeln!(&mut relatorio, "{:7} {}", contagem, palavra).unwrap();
    }

    Ok(relatorio)
}

async fn upload_handler(mut multipart: Multipart) -> impl IntoResponse {
    while let Ok(Some(field)) = multipart.next_field().await {
        let Some(file_name) = field.file_name().map(|s| s.to_string()) else {
            continue;
        };

        let Some(formato) = detectar_formato(&file_name) else {
            return (
                StatusCode::BAD_REQUEST,
                "Formato inválido. Envie apenas .txt, .pdf, .odt ou .docx.\n".to_string(),
            );
        };

        let bytes = match field.bytes().await {
            Ok(b) => b,
            Err(err) => {
                return (
                    StatusCode::BAD_REQUEST,
                    // format!("Erro ao ler upload: {}\n", err),
                    format!("Erro ao ler upload: {err:#}\n"),
                );
            }
        };

        let ext = Path::new(&file_name)
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("txt");

        let temp_path: PathBuf = std::env::temp_dir().join(format!(
            "wordcounter_{}_{}.{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos(),
            ext
        ));

        if let Err(err) = File::create(&temp_path).and_then(|mut f| f.write_all(&bytes)) {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                format!("Erro ao salvar arquivo temporário: {}\n", err),
            );
        }

        let caminho_clone = temp_path.clone();
        let resultado =
            tokio::task::spawn_blocking(move || gerar_relatorio(&caminho_clone, formato)).await;

        let _ = std::fs::remove_file(&temp_path);

        return match resultado {
            Ok(Ok(relatorio)) => (StatusCode::OK, relatorio),
            Ok(Err(err)) => (StatusCode::UNPROCESSABLE_ENTITY, format!("{}\n", err)),
            Err(err) => (
                StatusCode::INTERNAL_SERVER_ERROR,
                format!("Erro interno ao processar arquivo: {}\n", err),
            ),
        };
    }

    (
        StatusCode::BAD_REQUEST,
        "Nenhum arquivo enviado no campo multipart.\n".to_string(),
    )
}

#[tokio::main]
async fn main() {
    let porta = obter_porta();
    let endereco = format!("0.0.0.0:{}", porta);

    // let app = Router::new().route("/relatorio", post(upload_handler));

    let app = Router::new()    
    .route("/relatorio", post(upload_handler))
    .layer(DefaultBodyLimit::disable())
    .layer(RequestBodyLimitLayer::new(TAMANHO_BUFFER)); // 100 MB
    
    let listener = tokio::net::TcpListener::bind(endereco)
        .await
        .expect("Falha ao vincular à porta 8000");

    println!("API escutando em http://0.0.0.0:{}", porta);
    axum::serve(listener, app).await.unwrap();
}