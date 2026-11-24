#if UNITY_STANDALONE_WIN
using System;
using System.Collections;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using System.Reflection;
using Hitomiri.Core;
using Hitomiri.Unity;
using UnityEngine;
using UnityEngine.UI;

namespace Hitomiri.Validation
{
    public sealed class StudioResourceSmoke : MonoBehaviour
    {
        private const BindingFlags Private = BindingFlags.Instance | BindingFlags.NonPublic;
        private readonly List<string> results = new();
        private string report;
        private bool restore;

        [RuntimeInitializeOnLoadMethod(RuntimeInitializeLoadType.AfterSceneLoad)]
        private static void StartIfRequested()
        {
            var args = Environment.GetCommandLineArgs();
            int at = Array.IndexOf(args, "-hitomiri-studio-smoke");
            if (at < 0 || at + 1 >= args.Length) return;
            var probe = new GameObject("Studio export validation").AddComponent<StudioResourceSmoke>();
            probe.report = args[at + 1];
            probe.restore = args.Contains("-hitomiri-studio-restore");
            string output = Path.GetDirectoryName(probe.report);
            string library = PortStorage.NativeLibraryDirectory;
            FixtureStorage.Confined(output, Path.Combine(library, "music"));
            string root = Path.GetDirectoryName(library);
            SyntheticTrackFixture.SeedLibrary(root);
            Application.runInBackground = true;
            probe.StartCoroutine(probe.Run());
        }

        private IEnumerator Run()
        {
            yield return ProbeBoot.Wait();
            var shell = FindFirstObjectByType<GameShell>();
            var audio = FindFirstObjectByType<GameAudio>();
            Check(shell != null && shell.Booted && audio != null, "Isolated Windows Player boot");
            if (shell == null || audio == null) { Finish(); yield break; }
            var player = shell.ValidationProfile;
            var catalogue = OriginalContent.Load();
            var character = catalogue.Character("Studio/studio-character");
            Check(character.Id == "Studio/studio-character" && character.Locale("zh-CN").Names.SequenceEqual(new[] {"青", "青·棱镜"}),
                "Character catalogue lists both exported forms and their localized names");
            var portrait = character.ImageAsync(1, "lg");
            while (!portrait.IsCompleted) yield return null;
            Check(portrait.IsCompletedSuccessfully && portrait.Result != null && portrait.Result.width == 1024 && portrait.Result.height == 1300,
                "Character portrait decoded from external PNG");
            var box = OriginalUserBoxContent.Load();
            Check(box.Title("studio_first_export")?.Text == "FIRST EXPORT" && box.Title("studio_prism")?.Rarity == 5,
                "Two titles read from exported TSV");
            var plate = OriginalContentLibrary.TextureAsync("OriginalContent/Nameplates/studio-nameplate/image");
            while (!plate.IsCompleted) yield return null;
            Check(plate.IsCompletedSuccessfully && plate.Result != null && plate.Result.width == 576 && plate.Result.height == 228,
                "External nameplate image decoded at 576 x 228");
            Check(box.Voices.Any(v => v.Id == "studio-voice" && v.LongVoice && v.Clips.Length == 3), "Voice metadata and three events admitted");
            Check(audio.HitPacks.Entries.Any(entry => entry.Id == "studio-hits" && entry.Version == 2) &&
                audio.SystemPacks.Entries.Any(entry => entry.Id == "studio-system" && entry.Version == 1), "Both game ZIP readers accept Studio exports");

            if (restore)
            {
                Check(player.TitleId == "studio_first_export" && player.NameplateId == "studio-nameplate" &&
                    player.VoiceId == "studio-voice" && player.CharacterId == "Studio/studio-character",
                    "Title, nameplate, voice and character selections restored after restart");
                Check(audio.HitPacks.Active == "studio-hits" && audio.SystemPacks.Active == "studio-system",
                    "Both selected audio packs restored after restart");
                Finish();
                yield break;
            }

            var overlay = (SettingsOverlay)typeof(GameShell).GetField("settingsOverlay", Private).GetValue(shell);
            overlay.Open(SettingsTab.Audio, false);
            Click("Hit sound pack studio-hits");
            yield return Until(() => audio.HitPacks.Active == "studio-hits", "Hit sound selected in Settings");
            Click("System sounds mode");
            Click("System sound pack studio-system");
            yield return Until(() => audio.SystemPacks.Active == "studio-system", "System sound selected independently in Settings");
            var clips = (Dictionary<string, AudioClip>)typeof(GameAudio).GetField("packClips", Private).GetValue(audio);
            Check(clips.ContainsKey("tap_default_jc") && clips.ContainsKey("extap") && clips.ContainsKey("aircrush") && clips.ContainsKey("slideloop"),
                "EX TAP, graded TAP, AIR-CRUSH and loop audio are usable runtime clips");
            overlay.ResetPanel();

            shell.ValidationNavigate("library");
            yield return new WaitForSecondsRealtime(2);
            var selector = FindFirstObjectByType<OriginalMusicSelect>();
            if (selector != null)
            {
                var switching = (IEnumerator)typeof(OriginalMusicSelect).GetMethod("SwitchSection", Private).Invoke(selector, new object[] { "chara", false });
                yield return StartCoroutine(switching);
                var groups = (IEnumerable)typeof(OriginalMusicSelect).GetField("groups", Private).GetValue(selector);
                var characters = new List<string>();
                foreach (var group in groups)
                    foreach (var card in (IEnumerable)group.GetType().GetField("Cards").GetValue(group))
                        if (card.GetType().GetField("Character").GetValue(card) is OriginalCharacter item) characters.Add(item.Id);
                Check(characters.Contains(character.Id), "Imported character appears in the ready character carousel");
            }
            else Check(false, "Opened the game character selector");
            player.CharacterId = character.Id;
            player.CharacterVariation = 0;
            player.Save();

            shell.ValidationNavigate("library");
            yield return new WaitForSecondsRealtime(1);
            shell.ValidationNavigate("userBox");
            yield return new WaitForSecondsRealtime(2);
            var userBox = FindFirstObjectByType<OriginalUserBox>();
            Check(userBox != null, "Opened the game User Box");
            if (userBox != null)
            {
                yield return Equip(userBox, 0, "studio_first_export");
                Check(player.TitleId == "studio_first_export", "Equipped imported title");
                yield return Equip(userBox, 1, "studio-nameplate");
                Check(player.NameplateId == "studio-nameplate", "Equipped imported nameplate");
                yield return Equip(userBox, 2, "studio-voice");
                yield return new WaitForSecondsRealtime(1);
                Check(player.VoiceId == "studio-voice" && audio.Voice("scene_user_box_confirm") > 0, "Equipped imported voice and played its actual event");
                var leave = (IEnumerator)typeof(OriginalUserBox).GetMethod("Leave", Private).Invoke(userBox, null);
                yield return StartCoroutine(leave);
            }
            player.Save();
            Finish();
        }

        private IEnumerator Equip(OriginalUserBox box, int category, string id)
        {
            var type = typeof(OriginalUserBox);
            if (box.CategoryIndex != category)
                yield return StartCoroutine((IEnumerator)type.GetMethod("ChangeCategory", Private).Invoke(box, new object[] { category, 1 }));
            for (int attempt = 0; attempt < 32 && box.SelectedId != id; attempt++)
            {
                type.GetMethod("Move", Private).Invoke(box, new object[] { 1 });
                yield return new WaitForSecondsRealtime(.12f);
            }
            if (box.SelectedId == id) type.GetMethod("Equip", Private).Invoke(box, null);
        }

        private void Click(string name)
        {
            var button = FindObjectsByType<Button>(FindObjectsSortMode.None).FirstOrDefault(item => item.gameObject.name == name);
            if (button == null) Check(false, "Button " + name);
            else button.onClick.Invoke();
        }

        private IEnumerator Until(Func<bool> ready, string description)
        {
            float limit = Time.realtimeSinceStartup + 6;
            while (!ready() && Time.realtimeSinceStartup < limit) yield return null;
            Check(ready(), description);
            yield return null;
        }

        private void Check(bool pass, string detail) => results.Add((pass ? "PASS " : "FAIL ") + detail);

        private void Finish()
        {
            File.WriteAllLines(report, results);
            Application.Quit(results.Any(line => line.StartsWith("FAIL ", StringComparison.Ordinal)) ? 1 : 0);
        }
    }
}
#endif
