# Guía de Contribución y Flujo de Ramas

Este repositorio sigue un flujo de ramas ordenado para mantener `main` siempre estable y facilitar el desarrollo de nuevas funciones.

## Estructura de ramas

- **`main`**: contiene únicamente versiones estables o experimentales etiquetadas (por ejemplo `v0.4.0-experimental`). No se hacen cambios directos aquí; solo recibe merges desde `develop` o `hotfix/*`.
- **`develop`**: rama principal de integración donde se juntan las nuevas mejoras probadas antes de preparar una nueva versión.
- **`feature/<nombre>`**: para nuevas funcionalidades (por ejemplo `feature/empaquetado-rpm`, `feature/certificados-x509`). Se crean a partir de `develop` y se integran de vuelta en `develop`.
- **`fix/<nombre>`**: para correcciones de errores puntuales encontradas en pruebas.
- **`hotfix/<nombre>`**: correcciones urgentes sobre `main` (luego se sincronizan con `develop`).

## Cómo trabajar un cambio nuevo

```bash
# 1. Actualizar develop
git checkout develop
git pull origin develop

# 2. Crear una rama para tu mejora o arreglo
git checkout -b feature/mi-mejora

# 3. Hacer commits claros y concisos en español
git add .
git commit -m "Añadir soporte para..."

# 4. Subir tu rama y abrir un Pull Request hacia develop
git push -u origin feature/mi-mejora
```

## Etiquetas de versión (Tags)

Cada hito en `main` lleva una etiqueta semántica (`v0.4.0-experimental`, `v0.5.0`, etc.):

```bash
git checkout main
git merge --no-ff develop -m "Publicar versión v0.5.0"
git tag -a v0.5.0 -m "SEB-Linux v0.5.0"
git push origin main --tags
```

## Verificación antes de subir cambios

```bash
cargo test --workspace
cargo build --release --workspace
```
