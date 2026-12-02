"""Genera los resultados de referencia de la versión original (Python) para
comparar con la versión Rust.

Uso (desde la raíz del repositorio):

    pip install pillow python-barcode qrcode reportlab openpyxl
    python tests/equivalence/python_reference.py

Escribe:
  tests/equivalence/fixtures/*      archivos de entrada (xlsx, csv, tsv, txt)
  tests/equivalence/golden.json     resultados de la lógica (IMEIs, seriales, JSON...)
  tests/equivalence/golden_pdf/*    PDFs generados por ReportLab

La interfaz gráfica se reemplaza por objetos falsos: solo se ejecutan las
funciones de lógica y de etiquetas de legacy/main.py, sin modificarlas.
"""
import hashlib
import io
import json
import os
import random
import sys
import types
import zipfile

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
HERE = os.path.join(ROOT, "tests", "equivalence")
FIXTURES = os.path.join(HERE, "fixtures")
GOLDEN_PDF = os.path.join(HERE, "golden_pdf")
FONT_BOLD = os.path.join(ROOT, "assets", "fonts", "LiberationSans-Bold.ttf")
FONT_REGULAR = os.path.join(ROOT, "assets", "fonts", "LiberationSans-Regular.ttf")
FECHA = "01/12/2026 10:30"


# ---------------------------------------------------------------------------
# Stubs de la interfaz (customtkinter / tkinter) para poder importar main.py
# ---------------------------------------------------------------------------
class _Dummy:
    def __init__(self, *a, **k):
        pass

    def __getattr__(self, name):
        return _Dummy()

    def __call__(self, *a, **k):
        return _Dummy()


def _stub_module(name):
    mod = types.ModuleType(name)
    mod.__getattr__ = lambda attr: _Dummy
    sys.modules[name] = mod
    return mod


for _name in ["customtkinter", "tkinter", "tkinter.filedialog", "tkinter.messagebox"]:
    _stub_module(_name)
sys.modules["tkinter"].filedialog = sys.modules["tkinter.filedialog"]
sys.modules["tkinter"].messagebox = sys.modules["tkinter.messagebox"]
sys.modules["tkinter"].END = "end"
sys.modules["tkinter"].TclError = Exception

_cwd = os.getcwd()
sys.path.insert(0, os.path.join(ROOT, "legacy"))
import main as M  # noqa: E402

os.chdir(_cwd)

# Fuentes fijas (Liberation Sans) para que el resultado no dependa del sistema.
M.FONT_BOLD_PATH_TTF = FONT_BOLD
M.FONT_REGULAR_PATH_TTF = FONT_REGULAR
M.cargar_fuentes_pdf()
M.obtener_texto_fecha = lambda: FECHA

_quitar = {"value": True}
M.cargar_quitar_simbolos_tabletas_config = lambda: _quitar["value"]


# ---------------------------------------------------------------------------
# Objetos falsos para llamar a los métodos de la ventana
# ---------------------------------------------------------------------------
class FakeVar:
    def __init__(self, v):
        self.v = v

    def get(self):
        return self.v

    def set(self, v):
        self.v = v


class FakeText:
    def __init__(self, text=""):
        self.text = text

    def get(self, a, b):
        return self.text + "\n"

    def delete(self, *a):
        self.text = ""

    def insert(self, pos, t):
        self.text = self.text + t if pos != "1.0" else t + self.text

    def configure(self, **k):
        pass


class FakeLabel:
    def configure(self, **k):
        pass


def fake_app(**kw):
    app = types.SimpleNamespace()
    app.placeholder_text = "PLACEHOLDER_QR"
    app.masivo_placeholder_text = "PLACEHOLDER_MASIVO"
    app.proc_placeholder_text = "PLACEHOLDER_PROC"
    for k, v in kw.items():
        setattr(app, k, v)
    return app


def procesar(texto, omitir, quitar):
    app = fake_app(
        proc_input_textbox=FakeText(texto),
        proc_output_textbox=FakeText(""),
        proc_count_label=FakeLabel(),
        proc_copy_btn=FakeLabel(),
        quitar_simbolos_var=FakeVar(quitar),
        proc_omit_alternate_var=FakeVar(omitir),
    )
    app.proc_guardar_en_historial = lambda *a: None
    M.AppGeneradorEtiquetas.proc_extraer_imeis(app)
    out = app.proc_output_textbox.text
    if out == "No se encontraron IMEIs válidos." or not out:
        return []
    return out.split("\n")


def imeis_del_texto(texto, quitar):
    app = fake_app(imeis_textbox=FakeText(texto), quitar_simbolos_var=FakeVar(quitar))
    return M.AppGeneradorEtiquetas.obtener_imeis_del_texto(app)


def seriales_masivos(texto, quitar):
    app = fake_app(masivo_textbox=FakeText(texto), quitar_simbolos_var=FakeVar(quitar))
    return M.AppGeneradorEtiquetas.obtener_seriales_masivos_del_texto(app)


def limpiar_modelo(texto):
    app = fake_app(modelo_var=FakeVar(""))
    app.clipboard_get = lambda: texto
    M.AppGeneradorEtiquetas.pegar_modelo(app)
    return app.modelo_var.get()


# ---------------------------------------------------------------------------
# Casos de prueba
# ---------------------------------------------------------------------------
TEXTOS = [
    "",
    "350123456789012",
    "IMEI: 350123456789012\nIMEI2: 350123456789013\n350123456789012",
    "35012-34567-89012 y 35 0123 4567 89013",
    "3501234567890123 350123456789012a _350123456789014 350123456789015_",
    "TRG'220144785\nTRG’220144786\nabc\n",
    "Serial: DMPXK2ABCD12 IMEI 352345678901234 / 352345678901235",
    "٣٥٠١٢٣٤٥٦٧٨٩٠١٢ y ３５０１２３４５６７８９０１２",
    "²³⁴56789012345678 9",
    "a\r\nb 350123456789016\r352345678901237\x0b352345678901238",
    "  　350123456789019　  ",
    "\"350123456789020\",\"350123456789021\"",
]


def random_texts(n, seed):
    rnd = random.Random(seed)
    alphabet = (
        "0123456789" * 6
        + "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz"
        + "''’`\" \n\t-_.,;:/"
        + "ñÁé٣²　\x0b\x1c"
    )
    out = []
    for _ in range(n):
        parts = []
        for _ in range(rnd.randint(1, 12)):
            kind = rnd.random()
            if kind < 0.35:
                parts.append("".join(rnd.choice("0123456789") for _ in range(rnd.choice([14, 15, 15, 15, 16]))))
            elif kind < 0.55:
                parts.append(
                    "".join(rnd.choice("ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789'") for _ in range(rnd.randint(6, 24)))
                )
            else:
                parts.append("".join(rnd.choice(alphabet) for _ in range(rnd.randint(1, 10))))
            parts.append(rnd.choice([" ", "\n", ", ", "\t", "", "\r\n"]))
        out.append("".join(parts))
    return out


MODELOS_PEGADOS = [
    "iPhone 15 Pro Max Natural Titanium 256GB",
    "  iphone 13 midnight  ",
    "iPhone 12 Pro Pacific Blue",
    "Samsung Galaxy S24 Ultra Titanium Gray",
    "iPhone 14 (PRODUCT)RED Product Red",
]

CODE128 = [
    "350123456789012",
    "35012345678901",
    "TRG220144785",
    "TRG'220144785",
    "DMPXK2ABCD12",
    "ABC1234567xyz",
    "1",
    "12",
    "A1",
    "abc\tdef",
    "1234a5678b",
    "EJEMPLO12345",
    "ñ123",
    "ó9",
    "12345x",
]

QR_TEXTS = [
    "350123456789012",
    "\n".join("35012345678901%d" % i for i in range(10)),
    "\n".join("3501234567%05d" % i for i in range(60)),
    "https://www.google.com/maps/search/?api=1&query=" + "plaza+central+santo+domingo",
    "https://www.google.com/maps/search/?api=1&query=" + "18%C2%B030%2755.9%22N+69%C2%B051%2713.1%22W",
    "ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789",
    "12345678901234567890123",
    "HELLO WORLD 12345678901234567890123 abc",
]


def write_fixtures():
    os.makedirs(FIXTURES, exist_ok=True)
    # TXT
    with open(os.path.join(FIXTURES, "imeis.txt"), "w", encoding="utf-8", newline="") as f:
        f.write("iPhone 14 Pro\r\n350123456789012\r\n350123456789013\r\n\r\n35012345678901\r\n350123456789012\n")
    with open(os.path.join(FIXTURES, "seriales.txt"), "wb") as f:
        f.write("Lote tabletas Samsung Tab A9\nTRG'220144785\nTRG’220144786\nR58N12ABCDE\n\xff\xfecorrupto 1234567890\n".encode("utf-8").replace(b"corrupto", b"\xffcorrupto"))
    with open(os.path.join(FIXTURES, "sin_regex.txt"), "w", encoding="utf-8") as f:
        f.write("35012 34567 89012\n12-34-56\nabcdefghij\nhola mundo\n")
    # CSV / TSV
    with open(os.path.join(FIXTURES, "imeis.csv"), "w", encoding="utf-8-sig", newline="") as f:
        f.write('No,IMEI,Modelo\r\n1,\'350123456789012,"iPhone 13, 128GB"\r\n2,"350123456789014",Redmi Note 12\r\n3,"multi\nlinea 350123456789015",x\r\n')
    with open(os.path.join(FIXTURES, "puntoycoma.csv"), "w", encoding="utf-8") as f:
        f.write("serial;modelo\nR58N12ABCDE;Galaxy Tab\nTRG'220144785;Pixel 8\n\"abc\"\"def123456\";z\n")
    with open(os.path.join(FIXTURES, "datos.tsv"), "w", encoding="utf-8") as f:
        f.write("IMEI\tModelo\n352345678901234\tiPad Air\n352345678901235\tiPad Air\n")
    # XLSX con openpyxl (cadenas compartidas)
    try:
        import openpyxl

        wb = openpyxl.Workbook()
        ws = wb.active
        ws.append(["No", "IMEI", "Modelo", "Serial"])
        ws.append([1, "350123456789012", "iPhone 15 Pro Max", "TRG'220144785"])
        ws.append([2, 350123456789013, "iPhone 15 Pro Max", "R58N12ABCDE"])
        ws.append([3, "350123456789014", None, "DMPXK2ABCD12"])
        ws2 = wb.create_sheet("Otra")
        ws2.append(["352345678901234"])
        wb.save(os.path.join(FIXTURES, "openpyxl.xlsx"))
    except ImportError:
        print("openpyxl no disponible: se omite openpyxl.xlsx")
    # XLSX hecho a mano: inlineStr, números científicos, texto enriquecido, rPh.
    ns = "http://schemas.openxmlformats.org/spreadsheetml/2006/main"
    shared = (
        '<?xml version="1.0" encoding="UTF-8"?><sst xmlns="%s" count="3" uniqueCount="3">'
        "<si><t>Modelo</t></si>"
        '<si><r><t>iPhone </t></r><r><rPr><b/></rPr><t xml:space="preserve">16 Pro</t></r><rPh><t>x</t></rPh></si>'
        "<si><t>352345678901240&amp;</t></si>"
        "</sst>" % ns
    )
    sheet = (
        '<?xml version="1.0" encoding="UTF-8"?><worksheet xmlns="%s"><sheetData>'
        '<row r="1"><c r="A1" t="s"><v>0</v></c><c r="B1" t="inlineStr"><is><t>IMEI</t></is></c></row>'
        '<row r="2"><c r="A2" t="s"><v>1</v></c><c r="B2"><v>352345678901236</v></c></row>'
        '<row r="3"><c r="A3" t="s"><v>1</v></c><c r="B3"><v>3.52345678901237E+14</v></c></row>'
        '<row r="4"><c r="A4" t="s"><v>2</v></c><c r="B4" t="inlineStr"><is><t>352345678901238</t></is></c></row>'
        '<row r="5"><c r="A5" t="s"><v>9</v></c><c r="B5"><f>A1</f><v></v></c></row>'
        "</sheetData></worksheet>" % ns
    )
    with zipfile.ZipFile(os.path.join(FIXTURES, "manual.xlsx"), "w", zipfile.ZIP_DEFLATED) as z:
        z.writestr("[Content_Types].xml", "<Types/>")
        z.writestr("xl/worksheets/sheet2.xml", sheet.replace("352345678901236", "999999999999999"))
        z.writestr("xl/sharedStrings.xml", shared)
        z.writestr("xl/worksheets/sheet1.xml", sheet)


def sha(data):
    return hashlib.sha256(data).hexdigest()


def main():
    write_fixtures()
    golden = {"textos": [], "archivos": [], "modelos": [], "code128": [], "qr": [], "json": []}

    textos = TEXTOS + random_texts(300, 1234)
    for t in textos:
        entry = {"input": t, "procesar": {}, "qr_lineas": {}, "masivo": {}}
        for omitir in (False, True):
            for quitar in (False, True):
                entry["procesar"]["%d%d" % (omitir, quitar)] = procesar(t.strip(), omitir, quitar)
        for quitar in (False, True):
            entry["qr_lineas"][str(int(quitar))] = imeis_del_texto(t, quitar)
            entry["masivo"][str(int(quitar))] = seriales_masivos(t, quitar)
        entry["sanitizar"] = M.sanitizar_serial_tableta(t)
        golden["textos"].append(entry)

    for name in sorted(os.listdir(FIXTURES)):
        path = os.path.join(FIXTURES, name)
        res = {"file": name}
        res["imeis"], res["modelo_imeis"] = M.extraer_imeis_y_modelo_de_archivo(path)
        for quitar in (False, True):
            _quitar["value"] = quitar
            s, m = M.extraer_seriales_y_modelo_de_archivo(path)
            res["seriales_%d" % quitar] = s
            res["modelo_seriales_%d" % quitar] = m
        _quitar["value"] = True
        golden["archivos"].append(res)

    for t in MODELOS_PEGADOS:
        golden["modelos"].append({"input": t, "output": limpiar_modelo(t)})

    import barcode
    from barcode.writer import ImageWriter

    opts = {"module_height": 15.0, "module_width": 0.3, "quiet_zone": 6.5, "write_text": False, "text_distance": 5.0, "font_size": 10}
    for code in CODE128:
        entry = {"code": code}
        try:
            b = barcode.get_barcode_class("code128")(code, writer=ImageWriter())
            entry["modules"] = b.build()[0]
            img = b.render(opts).convert("L")
            entry["size"] = list(img.size)
            entry["sha256"] = sha(img.tobytes())
        except Exception as e:  # noqa: BLE001
            entry["error"] = type(e).__name__
        golden["code128"].append(entry)

    import qrcode

    for text in QR_TEXTS:
        for version, box, border in ((None, 8, 4), (1, 3, 1)):
            qr = qrcode.QRCode(version=version, error_correction=qrcode.constants.ERROR_CORRECT_L, box_size=box, border=border)
            qr.add_data(text)
            qr.make(fit=True)
            img = qr.make_image(fill_color="black", back_color="white").convert("L")
            golden["qr"].append(
                {
                    "text": text,
                    "start": version or 1,
                    "box": box,
                    "border": border,
                    "version": qr.version,
                    "rows": ["".join("1" if m else "0" for m in row) for row in qr.modules],
                    "size": list(img.size),
                    "sha256": sha(img.tobytes()),
                }
            )

    samples = [
        {"logo_enabled": True, "custom_modelos": ["iPhone 15", "Galaxy ñandú"], "imei_history": []},
        {"a": {"b": [1, 2.5, None, False, {}], "c": "x\"\\\n\t\x01\x7f é 😀"}, "d": 1e16, "e": -0.0001},
        json.load(open(os.path.join(ROOT, "destinatarios_etiquetas.json"), encoding="utf-8")),
    ]
    for s in samples:
        golden["json"].append(
            {"value": s, "ascii": json.dumps(s, indent=4), "unicode": json.dumps(s, indent=4, ensure_ascii=False)}
        )

    write_pdfs(golden)

    with open(os.path.join(HERE, "golden.json"), "w", encoding="utf-8") as f:
        json.dump(golden, f, indent=1, ensure_ascii=False)
    print("golden.json:", len(golden["textos"]), "textos,", len(golden["archivos"]), "archivos")


PDF_CASES = [
    # (nombre, tipo, args)
    ("barcode_logo", "barcode", {"modelo": "IPHONE 15 PRO MAX", "serial": "350123456789012", "logo": True}),
    ("barcode_sin_logo", "barcode", {"modelo": "GALAXY TAB A9", "serial": "TRG'220144785", "logo": False}),
    ("barcode_corto", "barcode", {"modelo": "X", "serial": "A1", "logo": False}),
    ("barcode_sin_serial", "barcode", {"modelo": "IPHONE 13", "serial": "", "logo": True}),
    ("masivo", "masivo", {"modelo": "IPAD AIR", "seriales": ["DMPXK2ABCD12", "350123456789013", "R58N12ABCDE"], "logo": True}),
    ("qr_10", "qr", {"modelo": "IPHONE 15 PRO MAX", "imeis": ["35012345678901%d" % i for i in range(10)], "logo": True}),
    ("qr_60", "qr", {"modelo": "IPHONE 16 PRO MAX 256GB DESERT TITANIUM EDICION", "imeis": ["3501234567%05d" % i for i in range(60)], "logo": False}),
    ("qr_1", "qr", {"modelo": "", "imeis": ["350123456789012"], "logo": True}),
    ("envio", "envio", {"dest": "LEONARDO VILLAS (SMARTWORLD SRL)", "origen": "yacelltech", "destino": "19°24'58.4\"N 70°38'32.3\"W", "cantidad": 2}),
    ("envio_largo", "envio", {"dest": "issa señal digital higuey sucursal principal del este número 2", "origen": "C. Gaviota 266", "destino": "", "cantidad": 1}),
    ("envio_sin_qr", "envio", {"dest": "Ñandú", "origen": "", "destino": "", "cantidad": 1}),
]


def write_pdfs(golden):
    import shutil

    os.makedirs(GOLDEN_PDF, exist_ok=True)
    logo = os.path.join(HERE, "logo_test.png")
    golden["pdfs"] = []
    for name, kind, a in PDF_CASES:
        if kind == "barcode":
            p = M._generar_etiqueta_barcode_pdf_temporal(a["modelo"], a["serial"], "", logo if a["logo"] else "")
        elif kind == "masivo":
            p = M._generar_lote_etiquetas_barcode_pdf_temporal(a["modelo"], a["seriales"], logo if a["logo"] else "")
        elif kind == "qr":
            p = M._generar_etiqueta_qr_pdf_temporal(a["modelo"], a["imeis"], logo if a["logo"] else "")
        else:
            p = M._generar_etiqueta_2x4_pdf_temporal(a["dest"], a["origen"], a["destino"], a["cantidad"])
        shutil.copy(p, os.path.join(GOLDEN_PDF, name + ".pdf"))
        golden["pdfs"].append({"name": name, "kind": kind, "args": a})


if __name__ == "__main__":
    main()
