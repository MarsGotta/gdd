"""Regenerate the four canonical PDFs: python3 web/scripts/documentos-pdf.py.
Requires Pandoc 3 and ReportLab 4 (python3 -m pip install reportlab).
"""

import re
import subprocess
from pathlib import Path
from urllib.parse import urljoin
from xml.etree import ElementTree as ET
from xml.sax.saxutils import escape, quoteattr

import reportlab
from reportlab.lib import colors
from reportlab.lib.pagesizes import A4
from reportlab.lib.styles import ParagraphStyle
from reportlab.lib.units import mm
from reportlab.pdfbase import pdfmetrics
from reportlab.pdfbase.ttfonts import TTFont
from reportlab.platypus import Paragraph, SimpleDocTemplate, Table, TableStyle

SOURCE = Path(__file__).resolve().parents[2] / "manifesto"
# The edition the Manifesto's byline names, as the site reads it: the PDFs never carry another.
VERSION = re.search(r"^Marcela Gotta\. (\d+\.\d+(?:\.\d+)?)", (SOURCE / "manifiesto.md").read_text(encoding="utf-8"), re.M).group(1)
FILES = [
    ("manifiesto.md", f"manifiesto-gdd-v{VERSION}.pdf", "Manifiesto", "es", "/manifiesto/"),
    ("manifesto.en.md", f"manifesto-gdd-v{VERSION}.pdf", "Manifesto", "en", "/en/manifesto/"),
    ("metodo.md", f"metodo-gdd-v{VERSION}.pdf", "El método", "es", "/metodo/"),
    ("method.en.md", f"method-gdd-v{VERSION}.pdf", "The method", "en", "/en/method/"),
]
BASE = "https://gate-driven.dev"
URLS = {name: BASE + route for name, _, _, _, route in FILES}
INK = colors.HexColor("#142336")
BLUE = colors.HexColor("#204879")
MUTED = colors.HexColor("#4C5B6D")
LINE = colors.HexColor("#C6D2DD")
PALE = colors.HexColor("#EDF3F8")

# These four fonts ship with ReportLab, so every PDF embeds the same glyphs.
for name, file in (("Vera", "Vera.ttf"), ("VeraBold", "VeraBd.ttf"),
                   ("VeraItalic", "VeraIt.ttf"), ("VeraBoldItalic", "VeraBI.ttf")):
    pdfmetrics.registerFont(TTFont(name, str(Path(reportlab.__file__).parent / "fonts" / file)))
pdfmetrics.registerFontFamily("Vera", "Vera", "VeraBold", "VeraItalic", "VeraBoldItalic")

BODY = ParagraphStyle("body", fontName="Vera", fontSize=10.4, leading=15,
                      textColor=INK, spaceAfter=6.5, allowWidows=0, allowOrphans=0)
TITLE = ParagraphStyle("title", parent=BODY, fontName="VeraBold", fontSize=29, leading=34,
                       spaceAfter=7, keepWithNext=True)
META = ParagraphStyle("byline", parent=BODY, fontSize=9, leading=13, textColor=MUTED, spaceAfter=16)
SECTION = ParagraphStyle("section", parent=BODY, fontName="VeraBold", fontSize=17, leading=21,
                         spaceBefore=9, spaceAfter=7, textColor=BLUE, keepWithNext=True)
SUBHEAD = ParagraphStyle("subhead", parent=SECTION, fontSize=12, leading=16, spaceBefore=6)
ITEM = ParagraphStyle("item", parent=BODY, leftIndent=16, bulletIndent=0, bulletFontName="VeraBold",
                      bulletFontSize=9, spaceAfter=5.5)
CELL = ParagraphStyle("cell", parent=BODY, fontSize=9.3, leading=13.2, spaceAfter=0)
COLUMN = ParagraphStyle("column", parent=CELL, fontName="VeraBold", textColor=BLUE)

def rich(node):
    """Keep inline markup and translate links to their public destinations."""
    result = escape(node.text or "")
    for child in node:
        text = rich(child)
        if child.tag == "a":
            href = child.attrib["href"]
            href = URLS[href] if href in URLS else urljoin(BASE, href)
            result += f'<a href={quoteattr(href)} color="#204879"><u>{text}</u></a>'
        elif child.tag in {"strong", "em", "code"}:
            tag = {"strong": "b", "em": "i", "code": "font"}[child.tag]
            attr = ' name="Courier"' if tag == "font" else ""
            result += f"<{tag}{attr}>{text}</{tag}>"
        else:
            raise ValueError(f"Unsupported inline Markdown element: {child.tag}")
        result += escape(child.tail or "")
    return result

def table(node, width):
    rows = [[Paragraph(rich(cell), COLUMN if cell.tag == "th" else CELL) for cell in row]
            for row in node.findall("./thead/tr") + node.findall("./tbody/tr")]
    fractions = {2: [.33, .67], 3: [.20, .42, .38], 4: [.17, .17, .40, .26]}[len(rows[0])]
    return Table(rows, colWidths=[width * f for f in fractions], repeatRows=1,
                 hAlign="LEFT", spaceAfter=10,
                 style=TableStyle([
                     ("BACKGROUND", (0, 0), (-1, 0), PALE),
                     ("VALIGN", (0, 0), (-1, -1), "TOP"),
                     ("LEFTPADDING", (0, 0), (-1, -1), 7),
                     ("RIGHTPADDING", (0, 0), (-1, -1), 7),
                     ("TOPPADDING", (0, 0), (-1, -1), 4.5),
                     ("BOTTOMPADDING", (0, 0), (-1, -1), 4.5),
                     ("LINEBELOW", (0, 0), (-1, -1), .45, LINE),
                 ]))

class Document(SimpleDocTemplate):
    def afterFlowable(self, flowable):
        if isinstance(flowable, Paragraph) and flowable.style in (SECTION, SUBHEAD):
            index = self.seq.next("section")
            key = f"section-{index}"
            self.canv.bookmarkPage(key)
            self.canv.addOutlineEntry(flowable.getPlainText(), key, level=int(flowable.style == SUBHEAD))

def render(name, output, short_title, language, route):
    html = subprocess.check_output(["pandoc", "-f", "gfm", "-t", "html5", "--wrap=none", SOURCE / name],
                                   encoding="utf-8")
    nodes = ET.fromstring(f"<article>{html}</article>")
    doc = Document(str(SOURCE / output), pagesize=A4, leftMargin=21*mm, rightMargin=21*mm,
                   topMargin=21*mm, bottomMargin=20*mm, title=nodes[0].text, author="Marcela Gotta",
                   creator="Gate-Driven Development", invariant=1, lang=language, subject=f"{short_title} · {VERSION}")

    def page(canvas, document):
        left, right = document.leftMargin + 6, A4[0] - document.rightMargin - 6
        canvas.saveState()
        canvas.setFillColor(MUTED)
        canvas.setFont("Vera", 8)
        canvas.drawString(left, A4[1] - 13*mm, "Gate-Driven Development")
        canvas.drawRightString(right, A4[1] - 13*mm, f"{short_title}  /  {VERSION}")
        canvas.setStrokeColor(LINE)
        canvas.line(left, A4[1] - 16*mm, right, A4[1] - 16*mm)
        canvas.drawString(left, 12*mm, "gate-driven.dev")
        canvas.linkURL(BASE + route, (left, 11*mm, left + 68, 16*mm))
        canvas.drawRightString(right, 12*mm, str(document.page))
        canvas.restoreState()

    story = []
    for index, node in enumerate(nodes):
        if node.tag in ("h1", "h2", "h3", "p"):
            style = {"h1": TITLE, "h2": SECTION, "h3": SUBHEAD, "p": META if index == 1 else BODY}[node.tag]
            paragraph = Paragraph(rich(node), style)
            if node.tag == "p" and "".join(node.itertext()).rstrip().endswith(":"):
                paragraph.keepWithNext = True
            story.append(paragraph)
        elif node.tag in ("ol", "ul"):
            for number, li in enumerate(node, start=int(node.attrib.get("start", 1))):
                label = f"{number}." if node.tag == "ol" else "•"
                blocks = li.findall("p")
                if blocks:
                    if len(blocks) != len(li):
                        raise ValueError(f"Unsupported nested list in {name}")
                    for i, block in enumerate(blocks):
                        story.append(Paragraph(rich(block), ITEM, bulletText=label if i == 0 else None))
                else:
                    story.append(Paragraph(rich(li), ITEM, bulletText=label))
        elif node.tag == "table":
            story.append(table(node, doc.width - 12))
        else:
            raise ValueError(f"Unsupported Markdown element in {name}: {node.tag}")
    doc.build(story, onFirstPage=page, onLaterPages=page)
    print(output, flush=True)

if __name__ == "__main__":
    for item in FILES:
        render(*item)
