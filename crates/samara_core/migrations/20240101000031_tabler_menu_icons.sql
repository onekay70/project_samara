-- Fasa UI: tukar ikon emoji → id Tabler lokal (ti-*) untuk menu & kad portal.
-- Client (icons.js) masih map emoji lama sebagai fallback.

UPDATE sys_menus SET icon = 'ti-layout-dashboard' WHERE icon IN ('📊');
UPDATE sys_menus SET icon = 'ti-users'             WHERE icon IN ('👥');
UPDATE sys_menus SET icon = 'ti-speakerphone'      WHERE icon IN ('📢', '📣');
UPDATE sys_menus SET icon = 'ti-clipboard-list'    WHERE icon IN ('📋');
UPDATE sys_menus SET icon = 'ti-layout-cards'      WHERE icon IN ('🎴');
UPDATE sys_menus SET icon = 'ti-folders'           WHERE icon IN ('🗂️', '🗂');
UPDATE sys_menus SET icon = 'ti-compass'           WHERE icon IN ('🧭');
UPDATE sys_menus SET icon = 'ti-world'             WHERE icon IN ('🌐');
UPDATE sys_menus SET icon = 'ti-settings'          WHERE icon IN ('⚙️', '⚙');
UPDATE sys_menus SET icon = 'ti-file-text'         WHERE icon IN ('📄', '📝');
UPDATE sys_menus SET icon = 'ti-mail'              WHERE icon IN ('📧', '✉️', '✉');
UPDATE sys_menus SET icon = 'ti-shield-lock'       WHERE icon IN ('🔐', '🛡️', '🛡');
UPDATE sys_menus SET icon = 'ti-printer'           WHERE icon IN ('🖨️', '🖨');
UPDATE sys_menus SET icon = 'ti-puzzle'            WHERE icon IN ('🧩');
UPDATE sys_menus SET icon = 'ti-package'           WHERE icon IN ('📦');
UPDATE sys_menus SET icon = 'ti-building'          WHERE icon IN ('🏢', '🏛️', '🏛');
UPDATE sys_menus SET icon = 'ti-tool'              WHERE icon IN ('🔧', '🛠️', '🛠');
UPDATE sys_menus SET icon = 'ti-link'              WHERE icon IN ('🔗');
UPDATE sys_menus SET icon = 'ti-bookmark'          WHERE icon IN ('📌');
UPDATE sys_menus SET icon = 'ti-home'              WHERE icon IN ('🏠');
UPDATE sys_menus SET icon = 'ti-bell'              WHERE icon IN ('🔔');
UPDATE sys_menus SET icon = 'ti-database'          WHERE icon IN ('🗄️', '🗄');
UPDATE sys_menus SET icon = 'ti-chart-bar'         WHERE icon IN ('📈');
UPDATE sys_menus SET icon = 'ti-sparkles'          WHERE icon IN ('🪄', '✨');

UPDATE portal_cards SET icon = 'ti-file-text'      WHERE icon IN ('📝');
UPDATE portal_cards SET icon = 'ti-shield-check'   WHERE icon IN ('🛡️', '🛡');
UPDATE portal_cards SET icon = 'ti-users'          WHERE icon IN ('👥');
UPDATE portal_cards SET icon = 'ti-bookmark'       WHERE icon IN ('📌');

UPDATE app_modules SET menu_icon = 'ti-speakerphone' WHERE menu_icon IN ('📣', '📢');
UPDATE app_modules SET menu_icon = 'ti-file-text'    WHERE menu_icon IN ('📝');
UPDATE app_modules SET menu_icon = 'ti-package'      WHERE menu_icon IN ('📦');
UPDATE app_modules SET menu_icon = 'ti-clipboard-list' WHERE menu_icon IN ('📋');
UPDATE app_modules SET menu_icon = 'ti-flask'        WHERE menu_icon IN ('🧪');
