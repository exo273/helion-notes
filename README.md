# Niva Docs

Editor de notas para Linux escrito en Rust con GTK 4 y libadwaita. Organiza tus documentos por espacios y cuadernos, crea subpáginas y trabaja con tablas, tarjetas, tableros Kanban, fórmulas y diagramas. Pulsa **Ctrl+P** para exportar un PDF con todas las subpáginas, tarjetas, índice interactivo y marcadores. También puedes exportar la página abierta a HTML desde **Exportar página**.

La biblioteca se guarda en el equipo con historial local de hasta 30 versiones por página y una copia de recuperación. La sincronización automática o manual con Nextcloud y el acceso de agentes por MCP son opcionales.

## Compilar e instalar

Necesitas Rust estable con Cargo, un compilador de C, pkg-config y las bibliotecas de desarrollo de GTK 4.12 o posterior, libadwaita 1.5 o posterior, GtkSourceView 5, WebKitGTK 6 y libsoup 3. Graphviz permite usar los diagramas simples.

```sh
cargo test --locked
cargo build --release --locked
cp target/release/niva-docs ./niva-docs
./instalar.sh
```

Para probar la app con una biblioteca independiente, ejecuta `./ejemplos.sh` después de compilar y copiar el ejecutable.

El repositorio incluye los recursos web locales de los editores de bloques y sus licencias en `engines/`. Solo se necesita npm si quieres reconstruir esos recursos.

Consulta el [manual en español](LEEME.md) para configurar Nextcloud, los agentes y los permisos de lectura.
