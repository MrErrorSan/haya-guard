// Round 2 sample data: the reminders word for word from quotes.json, and only the general link groups.
const QUOTES=[
 {
  "ar": "أَلَمْ يَعْلَم بِأَنَّ ٱللَّهَ يَرَىٰ",
  "en": "Does he not know that Allah sees?",
  "ref": "Qur'an 96:14"
 },
 {
  "ar": "قُل لِّلْمُؤْمِنِينَ يَغُضُّوا۟ مِنْ أَبْصَٰرِهِمْ وَيَحْفَظُوا۟ فُرُوجَهُمْ ۚ ذَٰلِكَ أَزْكَىٰ لَهُمْ ۗ إِنَّ ٱللَّهَ خَبِيرٌۢ بِمَا يَصْنَعُونَ",
  "en": "Tell the believing men to reduce [some] of their vision and guard their private parts. That is purer for them. Indeed, Allah is Acquainted with what they do. (The next ayah, 24:31, gives believing women the same command.)",
  "ref": "Qur'an 24:30"
 },
 {
  "ar": "وَلَا تَقْرَبُوا۟ ٱلزِّنَىٰٓ ۖ إِنَّهُۥ كَانَ فَٰحِشَةًۭ وَسَآءَ سَبِيلًۭا",
  "en": "And do not approach unlawful sexual intercourse. Indeed, it is ever an immorality and is evil as a way.",
  "ref": "Qur'an 17:32"
 },
 {
  "ar": "يَعْلَمُ خَآئِنَةَ ٱلْأَعْيُنِ وَمَا تُخْفِى ٱلصُّدُورُ",
  "en": "He knows that which deceives the eyes and what the breasts conceal.",
  "ref": "Qur'an 40:19"
 },
 {
  "ar": "وَأَمَّا مَنْ خَافَ مَقَامَ رَبِّهِۦ وَنَهَى ٱلنَّفْسَ عَنِ ٱلْهَوَىٰ فَإِنَّ ٱلْجَنَّةَ هِىَ ٱلْمَأْوَىٰ",
  "en": "But as for he who feared the position of his Lord and prevented the soul from [unlawful] inclination, then indeed, Paradise will be [his] refuge.",
  "ref": "Qur'an 79:40-41"
 },
 {
  "ar": "قُلْ يَٰعِبَادِىَ ٱلَّذِينَ أَسْرَفُوا۟ عَلَىٰٓ أَنفُسِهِمْ لَا تَقْنَطُوا۟ مِن رَّحْمَةِ ٱللَّهِ ۚ إِنَّ ٱللَّهَ يَغْفِرُ ٱلذُّنُوبَ جَمِيعًا ۚ إِنَّهُۥ هُوَ ٱلْغَفُورُ ٱلرَّحِيمُ",
  "en": "Say, \"O My servants who have transgressed against themselves [by sinning], do not despair of the mercy of Allah. Indeed, Allah forgives all sins. Indeed, it is He who is the Forgiving, the Merciful.\"",
  "ref": "Qur'an 39:53"
 },
 {
  "ar": "",
  "en": "Allah's Messenger (ﷺ) said, \"Whoever can guarantee (the chastity of) what is between his two jaw-bones and what is between his two legs (i.e. his tongue and his private parts), I guarantee Paradise for him.\"",
  "ref": "Sahih al-Bukhari 6474"
 },
 {
  "ar": "",
  "en": "The Prophet (ﷺ) said: \"The adultery of the eyes is the sight (to gaze at a forbidden thing)...\"",
  "ref": "Sahih al-Bukhari 6243 (excerpt)"
 },
 {
  "ar": "",
  "en": "The Messenger of Allah (ﷺ) said: \"Have Taqwa of Allah wherever you are, and follow an evil deed with a good one to wipe it out, and treat the people with good behavior.\"",
  "ref": "Jami` at-Tirmidhi 1987 (Hasan)"
 },
 {
  "ar": "",
  "en": "The Prophet (ﷺ) said: \"Every son of Adam sins, and the best of the sinners are the repentant.\"",
  "ref": "Jami` at-Tirmidhi 2499 (graded Hasan by al-Albani)"
 },
 {
  "ar": "وَقَالَ ٱلشَّيْطَٰنُ لَمَّا قُضِىَ ٱلْأَمْرُ إِنَّ ٱللَّهَ وَعَدَكُمْ وَعْدَ ٱلْحَقِّ وَوَعَدتُّكُمْ فَأَخْلَفْتُكُمْ ۖ وَمَا كَانَ لِىَ عَلَيْكُم مِّن سُلْطَٰنٍ إِلَّآ أَن دَعَوْتُكُمْ فَٱسْتَجَبْتُمْ لِى ۖ فَلَا تَلُومُونِى وَلُومُوٓا۟ أَنفُسَكُم ۖ مَّآ أَنَا۠ بِمُصْرِخِكُمْ وَمَآ أَنتُم بِمُصْرِخِىَّ ۖ إِنِّى كَفَرْتُ بِمَآ أَشْرَكْتُمُونِ مِن قَبْلُ ۗ إِنَّ ٱلظَّٰلِمِينَ لَهُمْ عَذَابٌ أَلِيمٌۭ",
  "en": "And Satan will say when the matter has been concluded, \"Indeed, Allah had promised you the promise of truth. And I promised you, but I betrayed you. But I had no authority over you except that I invited you, and you responded to me. So do not blame me; but blame yourselves. I cannot be called to your aid, nor can you be called to my aid. Indeed, I deny your association of me [with Allah] before. Indeed, for the wrongdoers is a painful punishment.\"",
  "ref": "Qur'an 14:22 (Surah Ibrahim)"
 },
 {
  "ar": "وَلَا تَحْسَبَنَّ ٱللَّهَ غَٰفِلًا عَمَّا يَعْمَلُ ٱلظَّٰلِمُونَ ۚ إِنَّمَا يُؤَخِّرُهُمْ لِيَوْمٍۢ تَشْخَصُ فِيهِ ٱلْأَبْصَٰرُ",
  "en": "And never think that Allah is unaware of what the wrongdoers do. He only delays them for a Day when eyes will stare [in horror].",
  "ref": "Qur'an 14:42 (Surah Ibrahim)"
 }
];
const ALTERNATIVES=[
 {
  "id": "general",
  "title": "Something better for the next ten minutes",
  "links": [
   [
    "Quran.com",
    "https://quran.com/",
    "Read or listen to a few ayat"
   ],
   [
    "Yaqeen Institute",
    "https://yaqeeninstitute.org/",
    "Articles and talks"
   ],
   [
    "Sunnah.com",
    "https://sunnah.com/",
    "Hadith collections"
   ]
  ]
 }
];
