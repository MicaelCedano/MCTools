# MCTools

Aplicación de escritorio para gestionar información de dispositivos móviles y generar etiquetas.

Desde la versión 4.0.0 está escrita 100% en Rust (interfaz con egui). Es un solo
`McTools.exe` para Windows que no necesita instalar nada más.

## Funciones

- **Procesador**: extrae IMEIs únicos de cualquier texto o archivo (Excel / CSV / TXT),
  con opción de omitir posiciones pares y quitar el símbolo `'` de seriales de tabletas.
  Guarda los últimos 10 procesos en un historial.
- **Código de Barras**: etiqueta 4×3" con logo, modelo, IMEI y Code128.
- **Impresión Masiva**: una etiqueta por serial, imprimir o guardar como PDF.
- **Código QR**: una etiqueta con todos los IMEIs en un QR.
- **Gestión de Destinatario**: etiqueta de envío con QR a Google Maps y lista de destinatarios guardados.
- **Configuración**: SumatraPDF, impresora, logo, fecha y seriales de tabletas.
- **Actualización automática** desde GitHub Releases.

## Archivos de datos (compatibles con versiones anteriores)

Se leen y escriben en la carpeta del ejecutable, con el mismo formato que antes:

| Archivo | Contenido |
| --- | --- |
| `etiqueta_config.json` | Modelos aprendidos, logo, fecha, impresora, SumatraPDF, historial |
| `destinatarios_etiquetas.json` | Destinatarios guardados |
| `logo.png` | Logo por defecto de las etiquetas |
| `arial.ttf` / `arialbd.ttf` | Opcionales; si no están se usan los de Windows |

## Desarrollo

```bash
cargo run                     # abrir la app
cargo test                    # tests (incluye la comparación con la versión original)
cargo build --release         # compilar
```

`tests/equivalence/python_reference.py` regenera los resultados de referencia
(`golden.json` y `golden_pdf/`) ejecutando la versión original en Python
(`legacy/main.py`). Los tests de Rust comparan contra esos archivos: textos del
procesador, importación de archivos, JSON byte a byte, Code128 y QR píxel a píxel
y los PDF rasterizados (necesita `pdftoppm` de Poppler).

## Publicar una versión

1. Cambiar `version` en `Cargo.toml` (por ejemplo `4.0.1`).
2. Crear y subir el tag: `git tag v4.0.1 && git push origin v4.0.1`.
3. GitHub Actions compila `McTools.exe` y crea el release con ese archivo.

Las instalaciones existentes (incluida la versión 3.x en Python) detectan el
release y se actualizan solas.

## Versión anterior

El código en Python (CustomTkinter) se conserva en `legacy/` como referencia.
