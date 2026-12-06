// FALLBACK ONLY (language overhaul, 2026-12-06): these wordlists are the last
// resort, not the detector. Every consumer first tries a structural signal —
// roles, document order, aria-pressed / aria-expanded / aria-haspopup, the
// [data-ad-rendering-role] markers, href patterns, or what an element contains
// — which Facebook's DOM provides in every interface language. A pattern below
// runs only when the structural check finds nothing (or the value being read
// is plain backend text with no DOM behind it at all). Facebook's own words
// for every button, badge and time BlindFB looks for, in each language seen so
// far (English, French, Vietnamese, Russian, Estonian, Czech, Slovak). Facebook
// mixes languages on one page — a French page can keep an English Share
// button — so every pattern accepts all of them. French values come from
// docs/fr-labels.md. Facebook writes the apostrophe as ’ (U+2019); patterns
// accept ' as well.
(() => {
  const A = "['’]";
  const exact = (body, flags = 'i') => new RegExp('^(?:' + body + ')$', flags);
  // "28", "1.2K", "1,9 K", "4 890" (with an ordinary, no-break or narrow no-break space).
  const COUNT = '[\\d.,]+(?:[\\s\\u00a0\\u202f]\\d{3})*(?:[\\s\\u00a0\\u202f]?[KMBkmb])?';
  // Reaction names on the picker and on a reacted Like button, per BlindFB keyword.
  const REACTIONS = {
    like: ['Like', `J${A}aime`, 'Thích', 'Нравится', 'Meeldib'],
    love: ['Love', `J${A}adore`, 'Yêu thích', 'Супер', 'Armastan'],
    care: ['Care', 'Solidaire', 'Thương thương', 'Мы вместе', 'Hoolin'],
    haha: ['Haha', 'Ха-ха', 'Hahaa!'],
    wow: ['Wow', 'Wouah', 'Ух ты!', 'Ohhoo!'],
    sad: ['Sad', 'Triste', 'Buồn', 'Сочувствую', 'Kurb'],
    angry: ['Angry', 'En colère', 'Grrr', 'Phẫn nộ', 'Возмутительно', 'Vihane'],
  };
  const ANY_REACTION = Object.values(REACTIONS).flat().join('|');
  const REMOVE = '(?:Remove|Retirer|Supprimer|Annuler|Eemalda|Удалить)\\s+';

  const L = {
    COUNT,
    // A reel or video card's comment button: "Comment", "Comment, 1.2K comments",
    // "Commenter", "Commenter, 1,9 K commentaires".
    comment: exact('Comment(?:, .+ comments?)?|Commenter(?:, .+ commentaires?)?|Kommenteeri(?:, .+ kommentaari?)?|Комментировать(?:, .+ коммент\\S*)?'),
    // Opens the comments of a Watch video ("Leave a comment" in English).
    leaveComment: exact('Leave a comment|Laissez un commentaire|Laisser un commentaire', ''),
    seeMore: exact('See more|Xem thêm|Voir plus|En voir plus|Afficher la suite|Kuva rohkem|Vaata rohkem|Показать больше'),
    // Words in a comment that are its actions, not its text.
    // "See original (Russian)": the language in brackets is optional.
    commentAction: exact(`Like|Reply|Edited|Нравится|Ответить|Отредактировано|See translation|See original(?: [(][^)]+[)])?|Hide translation|Rate this translation|Translation unavailable|Thích|Trả lời|Xem bản dịch|Xem bản gốc|J${A}aime|Répondre|Modifié|Voir la traduction|Voir l${A}original(?: [(][^)]+[)])?|Masquer la traduction|Odpovědět|Odpovedať|Meeldib|Vasta|Muudetud|Kuva tõlge|Kuva algses keeles(?: [(][^)]+[)])?|Показать перевод|Скрыть перевод|Показать оригинал(?: [(][^)]+[)])?`),
    // Facebook's own translation toggle on a post, a caption or a comment.
    seeTranslation: exact('See translation|Voir la traduction|Xem bản dịch|Kuva tõlge|Показать перевод'),
    hideTranslation: exact(`See originals?(?: [(][^)]+[)])?|Hide translation|Voir l${A}original(?: [(][^)]+[)])?|Masquer la traduction|Xem bản gốc|Ẩn bản dịch|Kuva algses keeles(?: [(][^)]+[)])?|Показать оригинал(?: [(][^)]+[)])?|Скрыть перевод`),
    // Badges on a comment's author line.
    commentBadge: exact('(?:by )?author|Top fan|Follow|Auteur|Fan assidu|Super fan|Suivre|Autor|Jälgi|Автор|Подписаться|·'),
    // A comment's own Like button, liked or not. Facebook labels it with the Like name
    // until you react, then "Remove <your reaction>" (Russian: Удалить реакцию "<name>"),
    // as its own CometUFIReactionLink source shows.
    commentLike: exact(`Like|Thích|J${A}aime|Нравится|Meeldib|Unlike|Je n${A}aime plus|${REMOVE}(?:${ANY_REACTION})|Удалить реакцию ["«]?(?:${ANY_REACTION})["»]?`),
    // The same button before any reaction.
    commentUnliked: exact(`Like|Thích|J${A}aime|Нравится|Meeldib`),
    // Czech and Slovak (Michal's languages): issue #30 taught them to viewReplies
    // and viewMoreComments but never to the Reply action itself, so on his Czech
    // Facebook prepare() found no Reply button and refused to send ("The selected
    // comment has no unique Reply action") — reported via blindDL issue #4.
    reply: exact('Reply|Trả lời|Répondre|Ответить|Odpovědět|Odpovedať|Vasta'),
    replyStart: /^(?:Reply|Trả lời|Répondre|Ответить|Odpovědět|Odpovedať|Vasta)(?!\p{L})/iu,
    // Buttons that load a comment's hidden replies: "View replies", "View 3 replies",
    // "View more replies". Never "Hide replies" — that would collapse them again.
    // Czech and Slovak (issue #30, Michal's languages, already taught to the audience
    // picker in issue #20 but never to this pattern, so his replies never loaded):
    // "Zobrazit odpovědi / 1 odpověď / další odpovědi", "Zobraziť odpovede / ďalšie
    // odpovede"; the noun stems cover every count declension (odpověď/odpovědi/odpovědí).
    viewReplies: exact(`View(?: more| previous)?(?: ${COUNT})? replies|View 1 reply|Afficher(?: les| plus de)?(?: ${COUNT})? réponses|Voir(?: les| plus de)?(?: ${COUNT})? réponses|Xem(?: thêm)?(?: ${COUNT})?(?: câu)? trả lời|Zobrazit(?: další| více| předchozí| všechny)?(?: ${COUNT})? odpově(?:ď|di|dí)|Zobraziť(?: ďalšie| viac| predchádzajúce| všetky)?(?: ${COUNT})? odpove(?:ď|de|dí)|Посмотреть(?: все| ещё| предыдущие)?(?: ${COUNT})? ответ(?:а|ов|ы)?|Показать(?: ещё)?(?: ${COUNT})? ответ(?:а|ов|ы)?|Смотреть(?: скрытые)? ответы|Kuva(?: veel| eelmised)?(?: ${COUNT})? vastus(?:t|ed|eid)?`),
    // Buttons that load more top-level comments: "View more comments", "View previous
    // comments". read() never pressed these, so a post's list stopped at Facebook's
    // first batch while its count (which includes replies) kept counting (issue #30).
    // Never a sort label ("Most relevant") and never "Hide comments".
    viewMoreComments: exact(`View(?: more| previous)?(?: ${COUNT})? comments|View ${COUNT} more comments|Voir(?: plus de| les)?(?: ${COUNT})? commentaires|Afficher(?: plus de| les)?(?: ${COUNT})? commentaires|Xem(?: thêm)?(?: ${COUNT})? bình luận|Xem các bình luận trước(?: đó)?|Zobrazit(?: další| více| předchozí)?(?: ${COUNT})? komentář(?:e|ů)?|Zobraziť(?: ďalšie| viac| predchádzajúce)?(?: ${COUNT})? komentár(?:e|ov)?|Посмотреть(?: ещё| предыдущие| все)?(?: ${COUNT})? комментари(?:и|ев|я|й)|Смотреть скрытые комментарии|Kuva(?: veel| rohkem| eelmised)(?: ${COUNT})? kommentaar(?:e|id)`),
    // The comment sort control: Facebook opens a post's comments under
    // "Most relevant", which silently hides comments it ranks low — the post
    // can say 18 comments while that view lists only 12, with no "View more
    // comments" button left to press. "All comments" is the only sort that
    // lists every comment, so read() switches to it when the control is there.
    commentSort: exact(`Most relevant(?: comments)?|Les plus pertinents|Phù hợp nhất|Nejrelevantnější|Najrelevantnejšie|Сначала актуальные|Самые актуальные|Kõige asjakohasemad`),
    allComments: exact(`All comments|Tous les commentaires|Tất cả bình luận|Všechny komentáře|Všetky komentáre|Все комментарии|Kõik kommentaarid`),
    // "Share", "Share X's post, 18 shares", "Partager la publication de X", "Partager, 4 partages".
    share: /^(?:Share|Partager|Jaga|Поделиться)(?!\p{L})/iu,
    shareNow: exact('Share now|Partager maintenant|Partager|Jaga kohe|Jaga|Поделиться'),
    shareNowExplicit: exact('Share now|Partager maintenant|Jaga kohe'),
    // Some layouts ask where to share first. The feed option opens the editor.
    shareToFeed: exact('Share to Feed|Partager sur le Fil'),
    // Closing an unsent share asks what to do with its draft.
    discardDraft: exact('Discard|Discard post|Supprimer le brouillon|Loobu|Сбросить'),
    editPrivacy: /^(?:Edit privacy|Modifier la confidentialité|Muuda privaatsust|Изменить конфиденциальность)/i,
    sharingWith: /(?:Sharing with|Partag[ée] avec\s*:?|Jagamine:|Аудитория:)\s*(.+?)\.?$/i,
    close: exact(`Close|Fermer|Fermer la boîte de dialogue de l${A}éditeur|Sule|Закрыть`),
    react: exact(`React(?: to .+['’]s post)?|Change (?:${ANY_REACTION}) reaction|Réagir(?: à la publication de .+)?|Отреагировать|Reageeri`),
    reactionsDialog: exact('Reactions|Réactions|Reaktsioonid|Реакции'),
    // A notification about several reels at once: "X posted 3 new reels" (French form supposed).
    manyReels: /\s(?:new reels|nouveaux reels|nouvelles vidéos reels)\b/i,
    nextReel: exact('Next Card|Next reel|Carte suivante|Reel suivant|Järgmine kaart|Следующая карточка'),
    // Lines of a reel card that are not its caption: badges, Follow and counts.
    captionNoise: exact(`·|Follow|Following|Verified account|Suivre|Abonné(?:e)?|Vous suivez .+|Compte vérifié|${COUNT}`),
    // Post and comment times, when the backend does not supply its own pattern.
    time: /^(?:\d+\s*(?:s|m|h|d|w|y|min|hr|day|week)s?|Just now|il y a .+|\d+\s*(?:j|sem\.?|ans?)|À l’instant|À l'instant|Hier.*|Aujourd’hui.*|Aujourd'hui.*|\d+\s*(?:сек|мин|ч|дн|нед|мес|г|л)\.?|Только что|Вчера.*|Äsja|\d+\s*(?:h|min|t|p|näd|k|a)(?:\s+tagasi)?)$/i,
    // The account named by a reels page title: "X Reels | Facebook", French supposed "Reels de X".
    reelsTitleAuthor: title => String(title || '').replace(/ \| Facebook$/, '').replace(/ Reels.*$/, '').replace(/^Reels (?:de |d’|d')/i, ''),
    // "See more" in any language: a short button right after text that Facebook cut
    // with "…" (its words are known only for the languages above).
    cutShort(element, text) {
      const parent = element && element.parentElement;
      if (!text || text.length > 40 || !parent || typeof parent.innerText !== 'string') return false;
      const whole = parent.innerText.trim();
      return whole.endsWith(text) && /(?:…|\.\.\.)$/.test(whole.slice(0, -text.length).trim());
    },
    // Text as the lines a reader sees, for the elements keep() accepts. Facebook splits one
    // line over inline spans and links (a mention, a hashtag, a translated phrase), so a line
    // ends only where the nearest non-inline box changes or at a <br>; read one text node per
    // line and a word could break in two. Emoji pictures (img alt) join the words around them.
    textLines(scope, keep) {
      const EMOJI = /^[\p{Extended_Pictographic}\p{Emoji_Component}]+$/u;
      const box = element => {
        if (typeof getComputedStyle !== 'function') return null;
        for (let e = element; e && e !== scope; e = e.parentElement) if (!/^(?:inline|contents)$/.test(getComputedStyle(e).display)) return e;
        return scope;
      };
      const walker = document.createTreeWalker(scope, NodeFilter.SHOW_TEXT | NodeFilter.SHOW_ELEMENT);
      const rows = [];
      let node, last = null;
      while ((node = walker.nextNode())) {
        const picture = node.nodeType === 1;
        if (picture && node.tagName === 'BR') { last = null; continue; }
        if (picture && !(node.tagName === 'IMG' && EMOJI.test(node.alt))) continue;
        const element = picture ? node : node.parentElement;
        if (!element || !keep(element)) continue;
        const block = element.closest('[dir=auto]'), line = box(element);
        const text = picture ? node.alt : node.nodeValue || '';
        if (last && ((block && last.block === block && (picture || last.picture)) || (line && last.line === line))) last.text += text;
        else rows.push(last = {block, line, text});
        last.picture = picture;
      }
      return rows.map(row => row.text);
    },
    // The picker button for one reaction keyword.
    reactionName: kind => exact((REACTIONS[kind] || []).join('|')),
    // What a reel's Like button says about the current reaction: 'none', a keyword, or
    // null when the label is not a Like button. Counts after a comma are ignored
    // ("J’aime, 28 réactions"). French may name the reaction itself instead of
    // "Remove <reaction>", so a bare non-Like name counts as that reaction.
    reelReaction(text, pressed) {
      const bare = String(text || '').replace(/,\s.*$/, '').trim();
      if (/^(?:React with Like to |Réagir avec J['’]aime à |Поставить Нравится )/i.test(bare) || /^Reageeri kasutaja .+ postitusele reaktsiooniga Meeldib$/i.test(bare)) return 'none';
      const removal = new RegExp('^' + REMOVE + '(.+)$', 'i').exec(bare);
      const name = (removal ? removal[1] : bare).split(/ from | de la publication de | de la publication d['’]| из публикации| kasutaja /i)[0].replace(/^реакцию\s+/i, '').replace(/^["«]|["»]$/g, '');
      const kind = Object.keys(REACTIONS).find(key => L.reactionName(key).test(name));
      if (!kind) return null;
      if (removal) return kind;
      return kind === 'like' && String(pressed) !== 'true' ? 'none' : kind;
    },
  };
  // --- Structural signals (language-independent; consumers try these first) ---
  // True when `b` comes after `a` in document order, whichever of the two
  // implements compareDocumentPosition. False when neither does (fixtures and
  // very old layouts), so a structural check can never fire on a guess.
  L.after = (a, b) => {
    try {
      if (a && b && typeof b.compareDocumentPosition === 'function' && (b.compareDocumentPosition(a) & 2)) return true;
      if (a && b && typeof a.compareDocumentPosition === 'function' && (a.compareDocumentPosition(b) & 4)) return true;
    } catch {}
    return false;
  };
  // The canonical order of Facebook's reaction picker, in every language:
  // Like, Love, Care, Haha, Wow, Sad, Angry. A picker dialog's choices can be
  // picked by index instead of by name.
  L.REACTION_ORDER = ['like', 'love', 'care', 'haha', 'wow', 'sad', 'angry'];
  // A post's action row, found from Facebook's own like_button marker: climb
  // from the marker to the first ancestor holding at least three buttons —
  // that row is Like, Comment, Share in this order in every language.
  // Returns the row's button roots in document order, or [] when the marker
  // or the row shape is not there.
  L.actionRowButtons = scope => {
    try {
      const like = scope && typeof scope.querySelector === 'function'
        ? scope.querySelector('[data-ad-rendering-role=like_button]') : null;
      if (!like) return [];
      for (let row = like; row && typeof row.querySelectorAll === 'function'; row = row.parentElement) {
        const buttons = [...new Set([...row.querySelectorAll('[role=button],button')]
          .map(element => (typeof element.closest === 'function' && element.closest('[role=button]')) || element))];
        if (buttons.length >= 3) return buttons;
        if (row === scope) break;
      }
    } catch {}
    return [];
  };
  // The post's Share button by shape: the last button of its action row.
  L.postShareButton = scope => {
    const buttons = L.actionRowButtons(scope);
    return buttons.length >= 3 ? buttons[buttons.length - 1] : null;
  };
  if (typeof window !== 'undefined') window.__blindfbLabels = L;
  if (typeof module !== 'undefined') module.exports = L;
})();
