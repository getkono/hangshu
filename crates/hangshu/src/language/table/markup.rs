//! Languages of markup and text.

use super::{Definition, syntax::*};
use crate::language::{At, Token};

#[rustfmt::skip]
pub(super) static LANGUAGES: &[Definition] = &[
    Definition::new(".NET Resource").extensions(&["resx"]).syntax(XML),
    Definition::new("AsciiDoc").extensions(&["adoc", "asciidoc"]).text(),
    Definition::new("ASP.NET").extensions(&["asax", "ascx", "asmx", "aspx", "master", "sitemap", "webinfo", "ashx", "axd"]).syntax(&[HTML_COMMENT, Token::block("<%--", "--%>"), Token::embed("<%", "%>", "C#"), SCRIPTS]),
    Definition::new("Astro").extensions(&["astro"]).syntax(&[Token::embed("---", "---", "TypeScript").at(At::FileStart), HTML_COMMENT, STARS, SCRIPTS]).verified(),
    Definition::new("AXAML").extensions(&["axaml"]).syntax(XML),
    Definition::new("Blade").extensions(&["blade.php", "blade"]).syntax(&[HTML_COMMENT, Token::block("{{--", "--}}"), Token::embed("@php", "@endphp", "PHP"), SCRIPTS]).verified(),
    Definition::new("Djot").extensions(&["dj", "djot"]).prose(),
    Definition::new("Go HTML").extensions(&["gohtml", "gotmpl", "html.tmpl"]).filenames(&["_helpers.tpl"]).syntax(&[HTML_COMMENT, Token::block("{{/*", "*/}}"), SCRIPTS]),
    Definition::new("Hamlet").extensions(&["hamlet"]).syntax(&[HTML_COMMENT, SCRIPTS]),
    Definition::new("Handlebars").extensions(&["hbs", "handlebars"]).syntax(&[HTML_COMMENT, Token::block("{{!--", "--}}"), Token::block("{{!", "}}"), SCRIPTS]),
    Definition::new("HTML").extensions(&["html", "htm", "hta", "html.hl", "xht", "xhtml"]).syntax(&[HTML_COMMENT, SCRIPTS]).verified(),
    Definition::new("Jinja2").extensions(&["j2", "jinja", "jinja2"]).syntax(&[Token::block("{#", "#}")]),
    Definition::new("Jupyter Notebooks").extensions(&["ipynb"]).filenames(&["notebook"]).notebook().verified().note("Cells count as their own languages."),
    Definition::new("Liquid").extensions(&["liquid"]).syntax(&[HTML_COMMENT, Token::block("{% comment %}", "{% endcomment %}"), SCRIPTS]),
    Definition::new("Markdown").extensions(&["md", "markdown", "livemd", "mdown", "mdwn", "mkd", "mkdn", "mkdown", "ronn", "workbook"]).filenames(&["contents.lr"]).aliases(&["md"]).prose().verified(),
    Definition::new("MDX").extensions(&["mdx"]).prose().verified(),
    Definition::new("MSBuild").extensions(&["csproj", "vbproj", "fsproj", "props", "targets", "wixproj", "filters"]).syntax(XML),
    Definition::new("Mustache").extensions(&["mustache"]).syntax(&[HTML_COMMENT, Token::block("{{!--", "--}}"), Token::block("{{!", "}}"), SCRIPTS]),
    Definition::new("NuGet Config").filenames(&["nuget.config", "packages.config", "nugetdefaults.config"]).syntax(XML),
    Definition::new("Org").extensions(&["org"]).text(),
    Definition::new("Plain Text").extensions(&["text", "txt"]).text(),
    Definition::new("Polly").extensions(&["polly"]).syntax(&[HTML_COMMENT, SCRIPTS]),
    Definition::new("Razor").extensions(&["cshtml", "razor"]).syntax(&[HTML_COMMENT, Token::block("@*", "*@"), SLASHES.at(At::FirstOnLine), STARS.at(At::FirstOnLine), SCRIPTS]),
    Definition::new("ReStructuredText").extensions(&["rst", "rest", "rest.txt", "rst.txt"]).text(),
    Definition::new("Ruby HTML").extensions(&["rhtml", "erb", "erb.deface"]).aliases(&["erb", "eruby"]).syntax(&[HTML_COMMENT, Token::block("<%#", "%>"), Token::embed("<%", "%>", "Ruby"), SCRIPTS]).verified(),
    Definition::new("Svelte").extensions(&["svelte"]).syntax(&[HTML_COMMENT, SCRIPTS]).verified(),
    Definition::new("SVG").extensions(&["svg"]).syntax(XML),
    Definition::new("Tera").extensions(&["tera"]).syntax(&[HTML_COMMENT, Token::block("{#", "#}"), SCRIPTS]),
    Definition::new("Twig").extensions(&["twig"]).syntax(&[HTML_COMMENT, Token::block("{#", "#}"), SCRIPTS]).note("`{#` inside a string opens a comment."),
    Definition::new("Unreal Markdown").extensions(&["udn"]).prose(),
    Definition::new("Visual Studio Project").extensions(&["vcproj", "vcxproj"]).syntax(XML),
    Definition::new("Vue").extensions(&["vue"]).syntax(&[HTML_COMMENT, SCRIPTS]).verified(),
    Definition::new("XAML").extensions(&["xaml"]).syntax(XML),
    Definition::new("XML").extensions(&["xml", "plist", "xsd", "wsdl", "rss", "atom", "storyboard", "xib", "wxs", "wxl", "wxi", "adml", "admx", "ant", "axml", "builds", "ccproj", "ccxml", "clixml", "cproject", "cscfg", "csdef", "ct", "depproj", "dita", "ditamap", "ditaval", "dll.config", "dotsettings", "fxml", "glade", "gmx", "gpx", "grxml", "hzp", "icls", "iml", "ivy", "jelly", "jsproj", "kml", "launch", "mdpolicy", "meta4", "mjml", "mxml", "natvis", "ndproj", "nproj", "nuspec", "odd", "osm", "pkgproj", "proj", "pt", "pubxml", "qhelp", "rbxmx", "rdf", "scxml", "sfproj", "shproj", "slnx", "srdf", "sttheme", "sublime-snippet", "tmcommand", "tml", "tmlanguage", "tmpreferences", "tmsnippet", "tmtheme", "ui", "urdf", "ux", "vsixmanifest", "vssettings", "vstemplate", "vxml", "wsb", "wsf", "x3d", "xacro", "xlf", "xliff", "xmi", "xml.dist", "xmp", "xproj", "xspec", "xul", "zcml"]).filenames(&[".classpath", ".cproject", ".project", "app.config", "settings.stylecop", "web.config", "web.debug.config", "web.release.config"]).syntax(XML).verified(),
    Definition::new("XSL").extensions(&["xsl", "xslt"]).syntax(XML),
];
