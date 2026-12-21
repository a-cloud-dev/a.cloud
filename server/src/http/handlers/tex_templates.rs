use acloud_api::TexProjectTemplate;

pub(super) fn template(
    kind: TexProjectTemplate,
    project_name: &str,
) -> Vec<(&'static str, String)> {
    let title = escape_tex(project_name);
    match kind {
        TexProjectTemplate::Blank => blank_template(&title),
        TexProjectTemplate::Article => article_template(&title),
        TexProjectTemplate::Journal => journal_template(&title),
        TexProjectTemplate::Thesis => thesis_template(&title),
    }
}

fn blank_template(title: &str) -> Vec<(&'static str, String)> {
    vec![(
        "main.tex",
        format!(
            "\\documentclass{{article}}\n\\usepackage{{amsmath}}\n\n\\title{{{title}}}\n\\author{{Author}}\n\\date{{\\today}}\n\n\\begin{{document}}\n\\maketitle\n\n\\section{{Introduction}}\nWrite your document here.\n\n\\end{{document}}\n"
        ),
    )]
}

fn article_template(title: &str) -> Vec<(&'static str, String)> {
    vec![
        (
            "main.tex",
            format!(
                "\\documentclass{{article}}\n\\usepackage{{amsmath}}\n\\usepackage{{booktabs}}\n\n\\title{{{title}}}\n\\author{{Research Team}}\n\\date{{\\today}}\n\n\\begin{{document}}\n\\maketitle\n\n\\input{{sections/introduction}}\n\\input{{sections/method}}\n\\input{{sections/results}}\n\n\\bibliographystyle{{plain}}\n\\bibliography{{references}}\n\n\\end{{document}}\n"
            ),
        ),
        (
            "sections/introduction.tex",
            "\\section{Introduction}\nThis article introduces the core problem and builds upon modular collaborative typesetting~\\cite{doe2026}.\n\n\\subsection{Motivation}\nLet $f(x)$ denote the observed signal across the domain $\\Omega$.\n".to_owned(),
        ),
        (
            "sections/method.tex",
            "\\section{Method}\nWe formulate the objective over parameters $\\theta \\in \\mathbb{R}^d$:\n\\[\n  \\mathcal{L}(\\theta) = \\frac{1}{N} \\sum_{i=1}^{N} \\left( y_i - f_\\theta(x_i) \\right)^2\n\\]\n".to_owned(),
        ),
        (
            "sections/results.tex",
            "\\section{Results}\nTable~\\ref{tab:summary} summarizes the evaluation across baseline configurations.\n\n\\begin{table}[h]\n\\centering\n\\begin{tabular}{lcc}\n\\toprule\nConfiguration & Latency (ms) & Accuracy \\\\\n\\midrule\nBaseline & 14.2 & 91.4\\% \\\\\nProposed & 5.8 & 96.8\\% \\\\\n\\bottomrule\n\\end{tabular}\n\\caption{Comparison of baseline and proposed configurations.}\n\\label{tab:summary}\n\\end{table}\n".to_owned(),
        ),
        (
            "references.bib",
            "@article{doe2026,\n  author  = {Doe, Jane and Smith, Alex},\n  title   = {Modular Collaborative Typesetting},\n  journal = {Journal of Document Engineering},\n  year    = {2026},\n  volume  = {14},\n  pages   = {1--12}\n}\n".to_owned(),
        ),
    ]
}

fn journal_template(title: &str) -> Vec<(&'static str, String)> {
    vec![
        (
            "main.tex",
            format!(
                "\\documentclass[twocolumn]{{article}}\n\\usepackage{{amsmath}}\n\\usepackage{{booktabs}}\n\n\\title{{{title}}}\n\\author{{First Author \\and Second Author}}\n\\date{{\\today}}\n\n\\begin{{document}}\n\\maketitle\n\n\\input{{sections/abstract}}\n\\input{{sections/introduction}}\n\\input{{sections/experiments}}\n\\input{{sections/conclusion}}\n\n\\bibliographystyle{{plain}}\n\\bibliography{{references}}\n\n\\end{{document}}\n"
            ),
        ),
        (
            "sections/abstract.tex",
            "\\begin{abstract}\nWe present a concise study demonstrating high-throughput analysis with reproducible bounds. Across three benchmarks, the method improves efficiency while maintaining strict accuracy guarantees.\n\\end{abstract}\n".to_owned(),
        ),
        (
            "sections/introduction.tex",
            "\\section{Introduction}\nModern scientific workflows demand fast iteration between prose, equations, and empirical tables~\\cite{rivera2026}. Our system models state transitions as:\n\\[\n  x_{t+1} = A x_t + B u_t\n\\]\n".to_owned(),
        ),
        (
            "sections/experiments.tex",
            "\\section{Experiments}\nWe evaluate convergence under varying step sizes $\\eta > 0$ following~\\cite{zhang2025}:\n\\begin{align}\n  \\theta_{k+1} &= \\theta_k - \\eta \\nabla \\mathcal{L}(\\theta_k) \\\\\n  \\|\\nabla \\mathcal{L}(\\theta_k)\\|_2 &\\le \\varepsilon\n\\end{align}\n".to_owned(),
        ),
        (
            "sections/conclusion.tex",
            "\\section{Conclusion}\nFuture work extends this formulation to distributed multi-agent settings.\n".to_owned(),
        ),
        (
            "references.bib",
            "@inproceedings{rivera2026,\n  author    = {Rivera, Luna and Patel, Sam},\n  title     = {Low-Latency Scientific Publishing},\n  booktitle = {Proceedings of Systems Research},\n  year      = {2026},\n  pages     = {42--55}\n}\n\n@book{zhang2025,\n  author    = {Zhang, Lin},\n  title     = {Foundations of Reproducible Research},\n  publisher = {Academic Press},\n  year      = {2025}\n}\n".to_owned(),
        ),
    ]
}

fn thesis_template(title: &str) -> Vec<(&'static str, String)> {
    vec![
        (
            "main.tex",
            format!(
                "\\documentclass{{report}}\n\\usepackage{{amsmath}}\n\\usepackage{{booktabs}}\n\n\\title{{{title}}}\n\\author{{Candidate Name}}\n\\date{{\\today}}\n\n\\begin{{document}}\n\\maketitle\n\\tableofcontents\n\n\\input{{chapters/01-introduction}}\n\\input{{chapters/02-background}}\n\\input{{chapters/03-evaluation}}\n\n\\bibliographystyle{{plain}}\n\\bibliography{{references}}\n\n\\end{{document}}\n"
            ),
        ),
        (
            "chapters/01-introduction.tex",
            "\\chapter{Introduction}\nThis thesis investigates scalable architectures for collaborative research environments~\\cite{zhang2025}.\n\n\\section{Research Questions}\n\\begin{enumerate}\n  \\item How can local compilation remain deterministic across platforms?\n  \\item What abstractions unify document editing and versioned storage?\n\\end{enumerate}\n".to_owned(),
        ),
        (
            "chapters/02-background.tex",
            "\\chapter{Background}\nWe formalize the core invariant using the discrete conservation relation:\n\\[\n  \\sum_{i=1}^{n} w_i = 1, \\quad w_i \\ge 0\n\\]\n".to_owned(),
        ),
        (
            "chapters/03-evaluation.tex",
            "\\chapter{Evaluation}\nAll measurements were executed in isolated workspaces with reproducible inputs.\n".to_owned(),
        ),
        (
            "references.bib",
            "@book{zhang2025,\n  author    = {Zhang, Lin},\n  title     = {Foundations of Reproducible Research},\n  publisher = {Academic Press},\n  year      = {2025}\n}\n".to_owned(),
        ),
    ]
}

pub(super) fn escape_tex(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for ch in value.chars() {
        match ch {
            '\\' => out.push_str("\\textbackslash{}"),
            '{' | '}' | '#' | '$' | '%' | '&' | '_' => {
                out.push('\\');
                out.push(ch);
            }
            '^' => out.push_str("\\^{}"),
            '~' => out.push_str("\\~{}"),
            _ => out.push(ch),
        }
    }
    out
}
