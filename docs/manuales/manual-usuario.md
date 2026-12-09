# Manual de Usuario — Cuentas Claras

## 1. Introducción
**Cuentas Claras** es una aplicación de finanzas personales y compartidas diseñada para funcionar de manera autónoma en tu dispositivo. Tus cuentas, movimientos, categorías, presupuestos y tasas de cambio se almacenan localmente en tu equipo bajo un modelo de registro inmutable (donde las correcciones generan ajustes sin borrar el historial original).

De forma opcional, puedes iniciar sesión para utilizar funciones sociales (amistades y grupos de gastos compartidos) o configurar la sincronización personal entre tus propios dispositivos.

---

## 2. Navegación y Cuenta de Usuario

### 2.1 Menú principal (`☰`)
En la esquina superior izquierda de todas las pantallas encontrarás el botón **☰**, que despliega la navegación principal:
* **Sección principal:** Mis Cuentas, Patrimonio, Tasas, Categorías y subcategorías, y Presupuestos.
* **Informes:** Patrimonio y evolución, Gasto por categoría y Evolución mensual.
* **Social:** Amigos y Grupos.
* **Sincronización y copia de seguridad personal:** Exportar libro, Importar una copia y Sincronización entre dispositivos.
* **Acerca de:** Información de versión, plataforma, servidor y diagnóstico de conexión.
* **Sesión:** En la parte inferior verás la opción **Iniciar sesión** o, si ya ingresaste, tu nombre de usuario (enlace a **Mi Perfil**) y **Cerrar sesión**.

### 2.2 Registro, inicio de sesión y perfil
* **Registro e inicio de sesión:** Puedes crear una cuenta con tu nombre visible, nombre de usuario y contraseña. Al escribir contraseñas o frases de seguridad, cada carácter se muestra brevemente durante unos instantes antes de ocultarse (`•`) para ayudarte a verificar lo que escribes sin comprometer tu privacidad.
* **Autonomía sin conexión o sin sesión:** Todas tus funciones personales funcionan sin necesidad de iniciar sesión ni tener acceso a internet.
* **Vencimiento de sesión:** Si tu sesión expira mientras usas una función social, la aplicación te avisará para que vuelvas a iniciar sesión sin afectar tus datos personales locales.

---

## 3. Gestión de Cuentas y Movimientos

### 3.1 Mis Cuentas
Desde la pantalla principal (**Mis Cuentas**) puedes:
* Crear nuevas cuentas indicando su **nombre**, **tipo** (*Efectivo*, *Banco*, *Billetera digital* o *Tarjeta*), **moneda** y **saldo inicial**.
* Consultar el saldo actual de cada cuenta y los subtotales agrupados por moneda.
* Abrir el detalle de cualquier cuenta para revisar su historial y composición.

### 3.2 Detalle de cuenta y composición del saldo
Al seleccionar una cuenta se muestra:
* **Saldo actual:** Calculado a partir de `Inicial + Ingresos − Gastos ± Ajustes`.
* **Historial de movimientos:** Lista cronológica con su categoría, fecha, nota y monto.
* **Distintivos de estado:**
  * **Corregido:** Movimiento original cuyo monto fue rectificado mediante un ajuste posterior (se muestra también su monto vigente).
  * **Ajuste:** Registro generado automáticamente para reflejar la diferencia de una corrección, indicando a qué movimiento original corresponde.
  * **Gasto de grupo:** Gasto incorporado automáticamente desde un grupo compartido.

### 3.3 Registrar un movimiento
Dentro del detalle de una cuenta, pulsa **+ Añadir movimiento**:
1. Selecciona el tipo: **+ Ingreso** o **− Gasto**.
2. Escribe una **nota** opcional (por ejemplo, *"Mercado del sábado"*). En los gastos, la aplicación analizará la nota y podrá **sugerirte automáticamente una categoría** basada en tus registros previos; puedes aceptarla, quitarla o elegir otra manualmente.
3. Elige una **categoría** o crea una al instante con el botón **+ Nueva**.
4. Ingresa el **monto** y la **fecha**.
5. Si un gasto hace que el saldo de la cuenta quede en negativo, verás un aviso preventivo con el saldo resultante; si el dato es real, puedes confirmarlo pulsando **Registrar de todos modos**.

### 3.4 Corregir o anular un movimiento
Para mantener la integridad de tu libro, los movimientos originales no se editan ni se borran directamente:
1. En el historial de la cuenta, pulsa **Corregir** junto al movimiento original.
2. Escribe el **monto correcto** (o escribe `0` si deseas anular el efecto del movimiento).
3. La pantalla te mostrará una vista previa del **ajuste** que se aplicará al saldo. Al confirmar, se registrará el ajuste y el movimiento original quedará marcado como **Corregido**.
*(Nota: Los ajustes y los gastos provenientes de grupos no se corrigen individualmente desde esta vista).*

---

## 4. Monedas y Tasas de Cambio

### 4.1 Catálogo de monedas y moneda base
En la sección **Tasas**:
* Puedes consultar las monedas incluidas y crear **nuevas monedas** indicando su código (ej. `COP`), símbolo, nombre y cantidad de decimales (de `0` a `8`).
* Puedes elegir tu **Moneda Base**, que será utilizada para consolidar tu patrimonio, presupuestos e informes.

### 4.2 Registrar y eliminar tasas de cambio
* **Registrar tasa:** Indica la moneda de origen, moneda de destino, tasa de conversión, fecha y fuente. Si solo existe la tasa en sentido contrario, el sistema puede utilizar su cálculo inverso automáticamente cuando corresponda.
* **Eliminar tasa:** Al eliminar una tasa desde el historial, esta deja de utilizarse para los cálculos consolidados. Si alguna consulta dependía de esa fecha, el sistema usará una tasa anterior disponible o te avisará si falta información.

---

## 5. Categorías y Subcategorías

En **Categorías y subcategorías** organizas la clasificación de tus ingresos y gastos en dos niveles:
* **Crear:** Pulsa **+ Nueva categoría** para crear una categoría principal (*Ingreso* o *Gasto*) o **+ Subcategoría** dentro de una categoría existente (hereda automáticamente el tipo de su categoría padre).
* **Renombrar:** Permite cambiar el nombre de una categoría o subcategoría en cualquier momento.
* **Archivar vs. Eliminar:**
  * Solo puedes **eliminar** una categoría que nunca haya tenido movimientos ni presupuestos asociados.
  * Si ya tiene historial, la aplicación te ofrecerá **archivarla**. Una categoría archivada deja de aparecer al registrar nuevos movimientos, pero se conserva en tus informes históricos. Puedes activar la casilla **Mostrar archivadas** para visualizarlas.
* **Categorías duplicadas:** Si tras sincronizar entre dispositivos aparecen dos categorías con el mismo nombre, ambas se conservan etiquetadas como **Duplicada** para no perder historial; revisa ambas y archiva la que no desees seguir usando.

---

## 6. Presupuestos

En **Presupuestos** puedes definir límites mensuales de gasto por categoría en tu moneda base:
1. Pulsa **+ Nuevo presupuesto** y selecciona la **categoría de gasto**, el **límite mensual** y el **umbral de aviso** (porcentaje entre `1 %` y `99 %` al cual deseas recibir alerta).
2. Selecciona la **fecha de consulta** para evaluar el estado del mes correspondiente.
3. Cada presupuesto mostrará su barra de progreso y uno de los siguientes estados:
   * **En orden:** El gasto acumulado está por debajo del umbral de aviso.
   * **Cerca del límite:** El gasto alcanzó o superó el porcentaje de aviso configurado.
   * **Excedido:** El gasto superó el límite mensual definido (se muestra también el monto excedido).
   * **Tasa faltante:** Si tienes gastos en otra moneda y falta una tasa de cambio para convertirlos a la moneda base, se mostrará el aviso indicando qué tasa falta en lugar de calcular un porcentaje incompleto.
4. Puedes **editar** el límite o umbral de un presupuesto o **quitarlo** cuando ya no lo necesites.

---

## 7. Patrimonio e Informes

### 7.1 Patrimonio
La pantalla **Patrimonio** ofrece dos niveles de consulta:
1. **Consulta puntual a una fecha:** Selecciona la **Moneda Base** y la **Fecha de consulta** para ver:
   * El saldo de cada cuenta a esa fecha.
   * Los subtotales agrupados por moneda.
   * El **Total Consolidado** en moneda base junto con el detalle de las **tasas utilizadas** (incluyendo fuente, fecha y si se aplicó tasa inversa).
   * Avisos claros en caso de faltar alguna tasa de cambio en o antes de la fecha consultada.
2. **Análisis y evolución mensual:** Filtra por rango de fechas (**Desde** / **Hasta**) y por cuenta para visualizar:
   * **Composición al cierre:** Gráfica de barras alternable **Por cuenta** o **Por moneda** y tabla detallada.
   * **Evolución mensual:** Gráfica de línea y tabla mes a mes. Si en algún mes falta una tasa de cambio, el mes queda marcado con el detalle de la tasa faltante sin inventar valores.

### 7.2 Gasto por Categoría
Permite analizar tus gastos en un rango de fechas (**Desde** / **Hasta**) y filtrados por una cuenta específica o todas las cuentas:
* Muestra el **Total gastado en el período** en moneda base.
* Desglosa cada categoría principal con su estado respecto al presupuesto (si tiene límite configurado) y permite desplegar sus **subcategorías**.
* Si falta una tasa de cambio para convertir algún gasto, se indica explícitamente qué tasa hace falta.

### 7.3 Evolución Mensual
Muestra el comportamiento mes a mes de tus ingresos, gastos y balance neto en un rango de fechas determinado, acompañados de su gráfica comparativa y avisos en caso de tasas de cambio faltantes.

---

## 8. Copias de Seguridad y Sincronización Personal

### 8.1 Exportar libro
Desde **Exportar libro** puedes generar un archivo de respaldo (`.ccl`) con todos los eventos de tu libro local:
* **Cifrar copia de seguridad (recomendado):** Protege el archivo con una **frase de seguridad de al menos 12 caracteres** (debes escribirla dos veces). **Importante:** si olvidas esta frase, el archivo cifrado será irrecuperable.
* **Exportar sin cifrar:** Guarda el respaldo en texto plano sin cifrado; úsalo únicamente en ubicaciones privadas y seguras.
* *Nota:* Por seguridad, la exportación nunca incluye tokens de sesión, credenciales, frases de cifrado ni configuración de cuentas por grupo.

### 8.2 Importar una copia
Desde **Importar una copia**:
1. Indica la ruta del archivo `.ccl` a importar.
2. Si el archivo está cifrado, mantén marcada la casilla correspondiente e ingresa su **frase de seguridad**.
3. Al finalizar, verás un resumen con:
   * **Eventos nuevos** incorporados a tu libro.
   * **Ya existentes** (conservados sin duplicarse).
   * **Rechazados** (junto con el identificador y motivo de rechazo, si los hubiera).

### 8.3 Sincronización entre dispositivos
Te permite mantener sincronizado tu libro personal entre varios equipos propios sin depender de la nube social:
1. Elige el tipo de destino:
   * **Carpeta local o compartida:** Ideal para unidades USB, carpetas en red local o carpetas sincronizadas en tu equipo.
   * **Repositorio Git:** Indica la URL o ruta del repositorio y, si requiere autenticación, tus credenciales o token.
2. Ingresa exactamente la **misma frase de cifrado** en todos tus dispositivos propios.
3. Pulsa **Sincronizar ahora** para intercambiar eventos y revisar el informe de eventos enviados, recibidos y rechazados.

---

## 9. Funciones Sociales: Amigos y Grupos

*(Requiere tener una sesión iniciada).*

### 9.1 Amigos
En la pantalla **Amigos** puedes:
* **Buscar amigo:** Escribe el **nombre de usuario exacto** de la persona y envíale una solicitud de amistad.
* **Gestionar solicitudes:** Aceptar o rechazar las solicitudes recibidas, consultar el estado de las solicitudes enviadas o eliminar amistades existentes.

### 9.2 Grupos y gastos compartidos
En la pantalla **Grupos** puedes administrar gastos compartidos con tus amigos:
1. **Crear grupo:** Pulsa **+ Nuevo grupo** e indica el nombre, la moneda del grupo, la fecha o actividad (ej. *"Viaje a Mérida"*) y una descripción opcional.
2. **Invitar miembros:** Si eres el administrador (creador) del grupo, selecciona a tus amigos en la sección **Miembros** para invitarlos. Los invitados verán la invitación en su panel para aceptarla o rechazarla.
3. **Configurar cuenta y categoría personal para el grupo:**
   * **Elegir cuenta:** Selecciona cuál de tus cuentas personales activas (en la misma moneda del grupo) se usará para registrar automáticamente tu parte de los gastos compartidos.
   * **Categoría de gasto:** Elige la categoría personal a la que se asignarán esos gastos (por defecto *Otros gastos*).
   * Si recibes gastos compartidos antes de asignar una cuenta, aparecerán como **partes pendientes de aplicar** hasta que elijas una cuenta compatible.
4. **Registrar gastos y consultar balances:**
   * Pulsa **+ Nuevo Gasto** para registrar un gasto indicando quién pagó, el concepto, monto, fecha y cómo se divide entre los miembros. Si la división tiene un ajuste mínimo de redondeo, se indicará junto a la parte correspondiente (`incluye 0,01 de redondeo`).
   * En **Balances del Grupo** verás quién tiene saldo a favor (`+`) y quién debe (`−`).
5. **Operación sin conexión y sincronización:**
   * Si registras un gasto de grupo sin conexión a internet, quedará guardado en la **Cola de envío sin conexión** (*Pendiente de envío*) y se enviará al sincronizar.
   * Puedes usar el botón **Sincronizar** para actualizar los cambios del grupo, o **Reiniciar cursor** si necesitas volver a verificar todo el historial desde cero sin duplicar gastos ya aplicados.

---

## 10. Acerca de y Diagnóstico

En la pantalla **Acerca de** puedes consultar:
* La **versión** instalada de la aplicación, la **plataforma** (*Windows*, *Linux*, etc.) y la dirección del **servidor** configurado.
* El botón **Ver esta versión en GitHub** para abrir la página de lanzamientos en tu navegador.
* El botón **Probar conexión con el servidor**, que mide la latencia de respuesta (si el servidor remoto estaba inactivo, puede tardar cerca de un minuto en responder).
