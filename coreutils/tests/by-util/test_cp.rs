// This file is part of the uutils coreutils package.
//
// For the full copyright and license information, please view the LICENSE
// file that was distributed with this source code.

// spell-checker:ignore (flags) reflink (fs) tmpfs (linux) filefrag rlimit Rlim NOFILE FSIZE SIGXFSZ clob btrfs neve ROOTDIR USERDIR outfile subvolume uufs xattrs ELOOP
// spell-checker:ignore bdfl hlsl IRWXO IRWXG nconfined matchpathcon libselinux-devel prwx doesnotexist reftests subdirs mksocket srwx dstlink mcstransd

use rstest::rstest;
use uucore::display::Quotable;

use uutests::util::TestScenario;
use uutests::{at_and_ucmd, new_ucmd, path, util_name};

use std::fs::set_permissions;

use std::io::Write;

use std::os::windows::fs::symlink_file;
use std::path::Path;

use std::thread::sleep;
use std::time::Duration;

static TEST_EXISTING_FILE: &str = "existing_file.txt";
static TEST_HELLO_WORLD_SOURCE: &str = "hello_world.txt";
static TEST_HELLO_WORLD_SOURCE_SYMLINK: &str =
    "hello_world.txt.link";
static TEST_HELLO_WORLD_DEST: &str = "copy_of_hello_world.txt";
static TEST_HELLO_WORLD_DEST_SYMLINK: &str =
    "copy_of_hello_world.txt.link";
static TEST_HOW_ARE_YOU_SOURCE: &str = "how_are_you.txt";
static TEST_HOW_ARE_YOU_DEST: &str = "hello_dir/how_are_you.txt";
static TEST_COPY_TO_FOLDER: &str = "hello_dir/";
static TEST_COPY_TO_FOLDER_FILE: &str = "hello_dir/hello_world.txt";
static TEST_COPY_FROM_FOLDER: &str = "hello_dir_with_file/";
static TEST_COPY_FROM_FOLDER_FILE: &str =
    "hello_dir_with_file/hello_world.txt";
static TEST_COPY_TO_FOLDER_NEW: &str = "hello_dir_new";
static TEST_COPY_TO_FOLDER_NEW_FILE: &str =
    "hello_dir_new/hello_world.txt";

static TEST_NONEXISTENT_FILE: &str = "nonexistent_file.txt";

// The destination's parent is compared with the current directory by name
// and then by device/inode, so a path that merely resolves to
// the current directory is accepted.
// The check must run before an existing destination is removed or backed up,
// otherwise a failed command still destroys data.
// `cp -rs dir out` with a relative dir: every link would be created in `out`,
// so refuse per file.
#[test]
fn test_cp_cp() {
    let (at, mut ucmd) = at_and_ucmd!();
    // Invoke our binary to make the copy.
    ucmd.arg(TEST_HELLO_WORLD_SOURCE)
        .arg(TEST_HELLO_WORLD_DEST)
        .succeeds();

    // Check the content of the destination file that was copied.
    assert_eq!(at.read(TEST_HELLO_WORLD_DEST), "Hello, World!\n");
}

#[test]
fn test_cp_existing_target() {
    let (at, mut ucmd) = at_and_ucmd!();
    ucmd.arg(TEST_HELLO_WORLD_SOURCE)
        .arg(TEST_EXISTING_FILE)
        .succeeds();

    // Check the content of the destination file
    assert_eq!(at.read(TEST_EXISTING_FILE), "Hello, World!\n");

    // No backup should have been created
    assert!(!at.file_exists(format!("{TEST_EXISTING_FILE}~")));
}

#[test]
fn test_cp_duplicate_files() {
    let (at, mut ucmd) = at_and_ucmd!();
    ucmd.arg(TEST_HELLO_WORLD_SOURCE)
        .arg(TEST_HELLO_WORLD_SOURCE)
        .arg(TEST_COPY_TO_FOLDER)
        .succeeds()
        .stderr_contains(format!(
            "source file '{TEST_HELLO_WORLD_SOURCE}' specified more than once"
        ));
    assert_eq!(at.read(TEST_COPY_TO_FOLDER_FILE), "Hello, World!\n");
}

#[test]
fn test_cp_duplicate_folder() {
    let (at, mut ucmd) = at_and_ucmd!();
    ucmd.arg("-r")
        .arg(TEST_COPY_FROM_FOLDER)
        .arg(TEST_COPY_FROM_FOLDER)
        .arg(TEST_COPY_TO_FOLDER)
        .succeeds()
        .stderr_contains(format!(
            "source directory '{TEST_COPY_FROM_FOLDER}' specified more than once"
        ));
    assert!(
        at.dir_exists(
            format!("{TEST_COPY_TO_FOLDER}/{TEST_COPY_FROM_FOLDER}")
                .as_str()
        )
    );
}

#[test]
fn test_cp_duplicate_directories_merge() {
    let (at, mut ucmd) = at_and_ucmd!();

    // Source directory 1
    at.mkdir_all("src_dir/subdir");
    at.write("src_dir/subdir/file1.txt", "content1");
    at.write("src_dir/subdir/file2.txt", "content2");

    // Source directory 2
    at.mkdir_all("src_dir2/subdir");
    at.write("src_dir2/subdir/file1.txt", "content3");

    // Destination
    at.mkdir("dest");

    // Perform merge copy
    ucmd.arg("-r")
        .arg("src_dir/subdir")
        .arg("src_dir2/subdir")
        .arg("dest")
        .succeeds();

    // Verify directory exists
    assert!(at.dir_exists("dest/subdir"));

    // file1.txt should be overwritten by src_dir2/subdir/file1.txt
    assert!(at.file_exists("dest/subdir/file1.txt"));
    assert_eq!(at.read("dest/subdir/file1.txt"), "content3");

    // file2.txt should remain from first copy
    assert!(at.file_exists("dest/subdir/file2.txt"));
    assert_eq!(at.read("dest/subdir/file2.txt"), "content2");
}

#[test]
fn test_cp_duplicate_files_normalized_path() {
    let (at, mut ucmd) = at_and_ucmd!();
    ucmd.arg(TEST_HELLO_WORLD_SOURCE)
        .arg(format!("./{TEST_HELLO_WORLD_SOURCE}"))
        .arg(TEST_COPY_TO_FOLDER)
        .succeeds()
        .stderr_contains(format!(
            "source file './{TEST_HELLO_WORLD_SOURCE}' specified more than once"
        ));
    assert_eq!(at.read(TEST_COPY_TO_FOLDER_FILE), "Hello, World!\n");
}

#[test]
fn test_cp_duplicate_files_with_plain_backup() {
    let (_, mut ucmd) = at_and_ucmd!();
    ucmd.arg(TEST_HELLO_WORLD_SOURCE)
        .arg(TEST_HELLO_WORLD_SOURCE)
        .arg(TEST_COPY_TO_FOLDER)
        .arg("--backup")
        .fails()
        // cp would skip duplicate src check and fail when it tries to overwrite the "just-created" file.
        .stderr_contains(
            "will not overwrite just-created 'hello_dir/hello_world.txt' with 'hello_world.txt",
        );
}

#[test]
fn test_cp_duplicate_files_with_numbered_backup() {
    let (at, mut ucmd) = at_and_ucmd!();
    // cp would skip duplicate src check and succeeds
    ucmd.arg(TEST_HELLO_WORLD_SOURCE)
        .arg(TEST_HELLO_WORLD_SOURCE)
        .arg(TEST_COPY_TO_FOLDER)
        .arg("--backup=numbered")
        .succeeds();
    at.file_exists(TEST_COPY_TO_FOLDER_FILE);
    at.file_exists(format!("{TEST_COPY_TO_FOLDER}.~1~"));
}

#[test]
fn test_cp_same_file() {
    let (at, mut ucmd) = at_and_ucmd!();
    let file = "a";

    at.touch(file);

    ucmd.arg(file)
        .arg(file)
        .fails_with_code(1)
        .stderr_contains(format!(
            "'{file}' and '{file}' are the same file"
        ));
}

#[test]
fn test_cp_multiple_files_target_is_file() {
    new_ucmd!()
        .arg(TEST_HELLO_WORLD_SOURCE)
        .arg(TEST_HELLO_WORLD_SOURCE)
        .arg(TEST_EXISTING_FILE)
        .fails()
        .stderr_contains("not a directory");
}

#[test]
fn test_cp_directory_not_recursive() {
    new_ucmd!()
        .arg(TEST_COPY_TO_FOLDER)
        .arg(TEST_HELLO_WORLD_DEST)
        .fails()
        .stderr_is(format!(
            "cp: -r not specified; omitting directory '{TEST_COPY_TO_FOLDER}'\n"
        ));
}

#[test]
fn test_cp_multiple_files() {
    let (at, mut ucmd) = at_and_ucmd!();
    ucmd.arg(TEST_HELLO_WORLD_SOURCE)
        .arg(TEST_HOW_ARE_YOU_SOURCE)
        .arg(TEST_COPY_TO_FOLDER)
        .succeeds();

    assert_eq!(at.read(TEST_COPY_TO_FOLDER_FILE), "Hello, World!\n");
    assert_eq!(at.read(TEST_HOW_ARE_YOU_DEST), "How are you?\n");
}

#[test]
fn test_cp_multiple_files_with_nonexistent_file() {
    let error_msg = "The system cannot find the file specified";

    let (at, mut ucmd) = at_and_ucmd!();
    ucmd.arg(TEST_HELLO_WORLD_SOURCE)
        .arg(TEST_NONEXISTENT_FILE)
        .arg(TEST_HOW_ARE_YOU_SOURCE)
        .arg(TEST_COPY_TO_FOLDER)
        .fails()
        .stderr_contains(error_msg);

    assert_eq!(at.read(TEST_COPY_TO_FOLDER_FILE), "Hello, World!\n");
    assert_eq!(at.read(TEST_HOW_ARE_YOU_DEST), "How are you?\n");
}

#[test]
fn test_cp_multiple_files_with_empty_file_name() {
    let error_msg = "The system cannot find the path specified";

    let (at, mut ucmd) = at_and_ucmd!();
    ucmd.arg(TEST_HELLO_WORLD_SOURCE)
        .arg("")
        .arg(TEST_HOW_ARE_YOU_SOURCE)
        .arg(TEST_COPY_TO_FOLDER)
        .fails()
        .stderr_contains(error_msg);

    assert_eq!(at.read(TEST_COPY_TO_FOLDER_FILE), "Hello, World!\n");
    assert_eq!(at.read(TEST_HOW_ARE_YOU_DEST), "How are you?\n");
}

#[test]
// FixME: for MacOS, this has intermittent failures; track repair progress at GH:uutils/coreutils/issues/1590
fn test_cp_recurse() {
    let (at, mut ucmd) = at_and_ucmd!();
    ucmd.arg("-r")
        .arg(TEST_COPY_FROM_FOLDER)
        .arg(TEST_COPY_TO_FOLDER_NEW)
        .succeeds();

    // Check the content of the destination file that was copied.
    assert_eq!(
        at.read(TEST_COPY_TO_FOLDER_NEW_FILE),
        "Hello, World!\n"
    );
}

#[test]
fn test_cp_recurse_several() {
    let (at, mut ucmd) = at_and_ucmd!();
    ucmd.arg("-r")
        .arg("-r")
        .arg(TEST_COPY_FROM_FOLDER)
        .arg(TEST_COPY_TO_FOLDER_NEW)
        .succeeds();

    // Check the content of the destination file that was copied.
    assert_eq!(
        at.read(TEST_COPY_TO_FOLDER_NEW_FILE),
        "Hello, World!\n"
    );
}

#[test]
fn test_cp_recurse_source_path_ends_with_slash_dot() {
    let source_dir = "source_dir";
    let target_dir = "target_dir";
    let file = "file";
    let (at, mut ucmd) = at_and_ucmd!();

    at.mkdir(source_dir);
    at.touch(format!("{source_dir}/{file}"));

    ucmd.arg("-r")
        .arg(format!("{source_dir}/."))
        .arg(target_dir)
        .succeeds()
        .no_output();
    assert!(at.file_exists(format!("{target_dir}/{file}")));
}

#[rstest]
#[case::dotdot("src/sub/..")]
#[case::dotdot_slash("src/sub/../")]
fn test_cp_recurse_source_ends_with_dotdot_existing_target(
    #[case] source: &str
) {
    let (at, mut ucmd) = at_and_ucmd!();
    at.mkdir_all("src/sub");
    at.touch("src/f");
    at.mkdir("dst");

    ucmd.args(&["-r", source, "dst"])
        .succeeds()
        .no_output();
    assert!(at.file_exists("dst/f"));
    assert!(at.dir_exists("dst/sub"));
    assert!(!at.file_exists("f"));
    assert!(!at.dir_exists("sub"));
}

#[test]
fn test_cp_with_dirs_t() {
    let (at, mut ucmd) = at_and_ucmd!();
    ucmd.arg("-t")
        .arg(TEST_COPY_TO_FOLDER)
        .arg(TEST_HELLO_WORLD_SOURCE)
        .succeeds();
    assert_eq!(at.read(TEST_COPY_TO_FOLDER_FILE), "Hello, World!\n");
}

#[test]
// FixME: for MacOS, this has intermittent failures; track repair progress at GH:uutils/coreutils/issues/1590
fn test_cp_with_dirs() {
    let scene = TestScenario::new(util_name!());
    let at = &scene.fixtures;

    scene
        .ucmd()
        .arg(TEST_HELLO_WORLD_SOURCE)
        .arg(TEST_COPY_TO_FOLDER)
        .succeeds();
    assert_eq!(at.read(TEST_COPY_TO_FOLDER_FILE), "Hello, World!\n");

    scene
        .ucmd()
        .arg(TEST_COPY_FROM_FOLDER_FILE)
        .arg(TEST_HELLO_WORLD_DEST)
        .succeeds();
    assert_eq!(at.read(TEST_HELLO_WORLD_DEST), "Hello, World!\n");
}

#[test]
fn test_cp_arg_target_directory() {
    let (at, mut ucmd) = at_and_ucmd!();
    ucmd.arg(TEST_HELLO_WORLD_SOURCE)
        .arg("-t")
        .arg(TEST_COPY_TO_FOLDER)
        .succeeds();

    assert_eq!(at.read(TEST_COPY_TO_FOLDER_FILE), "Hello, World!\n");
}

#[test]
fn test_cp_arg_no_target_directory() {
    new_ucmd!()
        .arg(TEST_HELLO_WORLD_SOURCE)
        .arg("-v")
        .arg("-T")
        .arg(TEST_COPY_TO_FOLDER)
        .fails()
        .stderr_is(format!(
            "cp: cannot overwrite directory '{TEST_COPY_TO_FOLDER}' with non-directory '{TEST_HELLO_WORLD_SOURCE}'\n"
        ));
}

#[test]
fn test_cp_arg_no_target_directory_with_recursive() {
    let (at, mut ucmd) = at_and_ucmd!();

    at.mkdir("dir");
    at.mkdir("dir2");
    at.touch("dir/a");
    at.touch("dir/b");

    ucmd.arg("-rT")
        .arg("dir")
        .arg("dir2")
        .succeeds()
        .no_output();

    assert!(at.plus("dir2").join("a").exists());
    assert!(at.plus("dir2").join("b").exists());
    assert!(!at.plus("dir2").join("dir").exists());
}

#[test]
fn test_cp_arg_no_target_directory_with_recursive_target_does_not_exists()
{
    let (at, mut ucmd) = at_and_ucmd!();

    at.mkdir("dir");
    at.touch("dir/a");
    at.touch("dir/b");

    let target = "create_me";
    assert!(!at.plus(target).exists());

    ucmd.arg("-rT")
        .arg("dir")
        .arg(target)
        .succeeds()
        .no_output();

    assert!(at.plus(target).join("a").exists());
    assert!(at.plus(target).join("b").exists());
    assert!(!at.plus(target).join("dir").exists());
}

/// A subdirectory named like the source must stay one level down (issue #15744).
#[rstest]
#[case::new_target(&["dir", "new"], "new")]
#[case::new_target_trailing_slash(&["dir", "new/"], "new")]
#[case::existing_target(&["dir", "existing"], "existing")]
#[case::source_trailing_slash(&["dir/", "new"], "new")]
#[case::source_curdir(&["dir/.", "new"], "new")]
#[case::existing_target_source_curdir(&["dir/.", "existing"], "existing"
)]
fn test_cp_no_target_directory_keeps_source_named_subdir(
    #[case] args: &[&str],
    #[case] target: &str,
) {
    let (at, mut ucmd) = at_and_ucmd!();
    at.mkdir_all("dir/dir");
    at.mkdir("existing");
    at.write("dir/f", "outer");
    at.write("dir/dir/f", "inner");
    at.write("dir/dir/g", "g");

    ucmd.arg("-rT")
        .args(args)
        .succeeds()
        .no_output();

    assert_eq!(at.read(format!("{target}/f")), "outer");
    assert!(at.dir_exists(format!("{target}/dir")));
    assert_eq!(at.read(format!("{target}/dir/f")), "inner");
    assert_eq!(at.read(format!("{target}/dir/g")), "g");
    assert!(!at.file_exists(format!("{target}/g")));
}

#[test]
fn test_cp_target_directory_is_file() {
    new_ucmd!()
        .arg("-t")
        .arg(TEST_HOW_ARE_YOU_SOURCE)
        .arg(TEST_HELLO_WORLD_SOURCE)
        .fails()
        .stderr_contains(format!(
            "'{TEST_HOW_ARE_YOU_SOURCE}' is not a directory"
        ));
}

#[test]
fn test_cp_arg_update_interactive_error() {
    new_ucmd!()
        .arg(TEST_HELLO_WORLD_SOURCE)
        .arg(TEST_HOW_ARE_YOU_SOURCE)
        .arg("-i")
        .fails()
        .no_stdout();
}

#[test]
fn test_cp_arg_update_none() {
    let (at, mut ucmd) = at_and_ucmd!();
    ucmd.arg(TEST_HELLO_WORLD_SOURCE)
        .arg(TEST_HOW_ARE_YOU_SOURCE)
        .arg("--update=none")
        .succeeds()
        .no_output();
    assert_eq!(at.read(TEST_HOW_ARE_YOU_SOURCE), "How are you?\n");
}

#[test]
fn test_cp_arg_update_none_fail() {
    let (at, mut ucmd) = at_and_ucmd!();
    ucmd.arg(TEST_HELLO_WORLD_SOURCE)
        .arg(TEST_HOW_ARE_YOU_SOURCE)
        .arg("--update=none-fail")
        .fails()
        .stderr_contains(format!(
            "not replacing '{TEST_HOW_ARE_YOU_SOURCE}'"
        ));
    assert_eq!(at.read(TEST_HOW_ARE_YOU_SOURCE), "How are you?\n");
}

#[test]
fn test_cp_arg_update_all() {
    let (at, mut ucmd) = at_and_ucmd!();

    ucmd.arg(TEST_HELLO_WORLD_SOURCE)
        .arg(TEST_HOW_ARE_YOU_SOURCE)
        .arg("--update=all")
        .succeeds()
        .no_output();

    assert_eq!(
        at.read(TEST_HOW_ARE_YOU_SOURCE),
        at.read(TEST_HELLO_WORLD_SOURCE)
    );
}

#[test]
fn test_cp_arg_update_older_dest_not_older_than_src() {
    let (at, mut ucmd) = at_and_ucmd!();

    let old = "test_cp_arg_update_dest_not_older_file1";
    let new = "test_cp_arg_update_dest_not_older_file2";
    let old_content = "old content\n";
    let new_content = "new content\n";

    at.write(old, old_content);
    at.write(new, new_content);

    ucmd.arg(old)
        .arg(new)
        .arg("--update=older")
        .succeeds()
        .no_output();

    assert_eq!(at.read(new), "new content\n");
}

#[test]
fn test_cp_arg_update_older_dest_not_older_than_src_no_verbose_output()
{
    let (at, mut ucmd) = at_and_ucmd!();

    let old = "test_cp_arg_update_dest_not_older_file1";
    let new = "test_cp_arg_update_dest_not_older_file2";
    let old_content = "old content\n";
    let new_content = "new content\n";

    at.write(old, old_content);
    at.write(new, new_content);

    ucmd.arg(old)
        .arg(new)
        .arg("--verbose")
        .arg("--update=older")
        .succeeds()
        .no_output();

    assert_eq!(at.read(new), "new content\n");
}

#[test]
fn test_cp_arg_update_older_dest_older_than_src() {
    let (at, mut ucmd) = at_and_ucmd!();

    let old = "test_cp_arg_update_dest_older_file1";
    let new = "test_cp_arg_update_dest_older_file2";
    let old_content = "old content\n";
    let new_content = "new content\n";

    let mut f = at.make_file(old);
    f.write_all(old_content.as_bytes())
     .unwrap();
    f.set_modified(std::time::UNIX_EPOCH)
     .unwrap();

    at.write(new, new_content);

    ucmd.arg(new)
        .arg(old)
        .arg("--update=older")
        .succeeds()
        .no_output();

    assert_eq!(at.read(old), "new content\n");
}

#[test]
fn test_cp_arg_update_older_dest_older_than_src_with_verbose_output()
{
    let (at, mut ucmd) = at_and_ucmd!();

    let old = "test_cp_arg_update_dest_older_file1";
    let new = "test_cp_arg_update_dest_older_file2";
    let old_content = "old content\n";
    let new_content = "new content\n";

    let mut f = at.make_file(old);
    f.write_all(old_content.as_bytes())
     .unwrap();
    f.set_modified(std::time::UNIX_EPOCH)
     .unwrap();

    at.write(new, new_content);

    ucmd.arg(new)
        .arg(old)
        .arg("--verbose")
        .arg("--update=older")
        .succeeds()
        .no_stderr()
        .stdout_is(format!("'{new}' -> '{old}'\n"));

    assert_eq!(at.read(old), "new content\n");
}

#[test]
fn test_cp_arg_update_short_no_overwrite() {
    // same as --update=older
    let (at, mut ucmd) = at_and_ucmd!();

    let old = "test_cp_arg_update_short_no_overwrite_file1";
    let new = "test_cp_arg_update_short_no_overwrite_file2";
    let old_content = "old content\n";
    let new_content = "new content\n";

    let mut f = at.make_file(old);
    f.write_all(old_content.as_bytes())
     .unwrap();
    f.set_modified(std::time::UNIX_EPOCH)
     .unwrap();

    at.write(new, new_content);

    ucmd.arg(old)
        .arg(new)
        .arg("-u")
        .succeeds()
        .no_output();

    assert_eq!(at.read(new), "new content\n");
}

#[test]
fn test_cp_arg_update_short_overwrite() {
    // same as --update=older
    let (at, mut ucmd) = at_and_ucmd!();

    let old = "test_cp_arg_update_short_overwrite_file1";
    let new = "test_cp_arg_update_short_overwrite_file2";
    let old_content = "old content\n";
    let new_content = "new content\n";

    let mut f = at.make_file(old);
    f.write_all(old_content.as_bytes())
     .unwrap();
    f.set_modified(std::time::UNIX_EPOCH)
     .unwrap();

    at.write(new, new_content);

    ucmd.arg(new)
        .arg(old)
        .arg("-u")
        .succeeds()
        .no_output();

    assert_eq!(at.read(old), "new content\n");
}

#[rstest]
#[case::all(&["--update=all", "-u"])]
#[case::none_with_backup(&["--update=none", "-u", "-b"])]
#[case::all_between_short(&["-u", "--update=all", "-u"])]
fn test_cp_arg_update_short_after_long(#[case] args: &[&str]) {
    // the last of -u and --update decides
    let (at, mut ucmd) = at_and_ucmd!();
    at.make_file("src")
      .set_modified(std::time::UNIX_EPOCH)
      .unwrap();
    at.write("dest", "dest\n");

    ucmd.args(args)
        .args(&["src", "dest"])
        .succeeds()
        .no_output();

    assert_eq!(at.read("dest"), "dest\n");
}

#[rstest]
#[case::all(&["-u", "--update=all"])]
#[case::all_after_two_short(&["-u", "-u", "--update=all"])]
#[case::all_with_backup(&["-u", "--update=all", "-b"])]
fn test_cp_arg_update_long_after_short(#[case] args: &[&str]) {
    let (at, mut ucmd) = at_and_ucmd!();
    let mut src = at.make_file("src");
    src.write_all(b"src\n").unwrap();
    src.set_modified(std::time::UNIX_EPOCH)
       .unwrap();
    at.write("dest", "dest\n");

    ucmd.args(args)
        .args(&["src", "dest"])
        .succeeds()
        .no_output();

    assert_eq!(at.read("dest"), "src\n");
    assert_eq!(at.file_exists("dest~"), args.contains(&"-b"));
}

#[test]
fn test_cp_arg_update_none_then_all() {
    // take last if multiple update args are supplied,
    // update=all wins in this case
    let (at, mut ucmd) = at_and_ucmd!();

    let old = "test_cp_arg_update_none_then_all_file1";
    let new = "test_cp_arg_update_none_then_all_file2";
    let old_content = "old content\n";
    let new_content = "new content\n";

    let mut f = at.make_file(old);
    f.write_all(old_content.as_bytes())
     .unwrap();
    f.set_modified(std::time::UNIX_EPOCH)
     .unwrap();

    at.write(new, new_content);

    ucmd.arg(old)
        .arg(new)
        .arg("--update=none")
        .arg("--update=all")
        .succeeds()
        .no_output();

    assert_eq!(at.read(new), "old content\n");
}

#[test]
fn test_cp_arg_update_all_then_none() {
    // take last if multiple update args are supplied,
    // update=none wins in this case
    let (at, mut ucmd) = at_and_ucmd!();

    let old = "test_cp_arg_update_all_then_none_file1";
    let new = "test_cp_arg_update_all_then_none_file2";
    let old_content = "old content\n";
    let new_content = "new content\n";

    let mut f = at.make_file(old);
    f.write_all(old_content.as_bytes())
     .unwrap();
    f.set_modified(std::time::UNIX_EPOCH)
     .unwrap();

    at.write(new, new_content);

    ucmd.arg(old)
        .arg(new)
        .arg("--update=all")
        .arg("--update=none")
        .succeeds()
        .no_output();

    assert_eq!(at.read(new), "new content\n");
}

#[test]
fn test_cp_arg_interactive() {
    let (at, mut ucmd) = at_and_ucmd!();
    at.touch("a");
    at.touch("b");
    ucmd.args(&["-i", "a", "b"])
        .pipe_in("N\n")
        .fails()
        .no_stdout()
        .stderr_is("cp: overwrite 'b'? ");
}

#[test]
fn test_cp_arg_interactive_update_overwrite_newer() {
    // -u -i won't show the prompt to validate the override or not
    // Therefore, the error code will be 0
    let (at, mut ucmd) = at_and_ucmd!();
    at.touch("a");
    at.touch("b");
    ucmd.args(&["-i", "-u", "a", "b"])
        .pipe_in("")
        .succeeds()
        .no_stdout();
    // Make extra sure that closing stdin behaves identically to piping-in nothing.
    let (at, mut ucmd) = at_and_ucmd!();
    at.touch("a");
    at.touch("b");
    ucmd.args(&["-i", "-u", "a", "b"])
        .succeeds()
        .no_stdout();
}

#[test]
fn test_cp_arg_interactive_update_overwrite_older() {
    // -u -i *WILL* show the prompt to validate the override.
    // Therefore, the error code depends on the prompt response.
    // Option N
    let (at, mut ucmd) = at_and_ucmd!();
    at.touch("b");
    sleep(Duration::from_millis(100));
    at.touch("a");
    ucmd.args(&["-i", "-u", "a", "b"])
        .pipe_in("N\n")
        .fails_with_code(1)
        .no_stdout()
        .stderr_is("cp: overwrite 'b'? ");

    // Option Y
    let (at, mut ucmd) = at_and_ucmd!();
    at.touch("b");
    sleep(Duration::from_millis(100));
    at.touch("a");
    ucmd.args(&["-i", "-u", "a", "b"])
        .pipe_in("Y\n")
        .succeeds()
        .no_stdout();
}

#[test]
fn test_cp_arg_interactive_verbose() {
    let (at, mut ucmd) = at_and_ucmd!();
    at.touch("a");
    at.touch("b");
    ucmd.args(&["-vi", "a", "b"])
        .pipe_in("N\n")
        .fails()
        .stderr_is("cp: overwrite 'b'? ")
        .no_stdout();
}

#[test]
fn test_cp_arg_interactive_verbose_clobber() {
    let (at, mut ucmd) = at_and_ucmd!();
    at.touch("a");
    at.touch("b");
    ucmd.args(&["-vin", "--debug", "a", "b"])
        .succeeds()
        .stdout_contains("skipped 'b'");
}

// A hard link shares the source's inode, so `cp --link` must not change the
// mode of the file it links to.
#[test]
// Android's app-private filesystem refuses hard links.
// Android's app-private filesystem refuses hard links.
#[test]
fn test_cp_arg_symlink() {
    let (at, mut ucmd) = at_and_ucmd!();
    ucmd.arg(TEST_HELLO_WORLD_SOURCE)
        .arg("--symbolic-link")
        .arg(TEST_HELLO_WORLD_DEST)
        .succeeds();

    assert!(at.is_symlink(TEST_HELLO_WORLD_DEST));
    assert_eq!(
        std::fs::read_link(at.plus(TEST_HELLO_WORLD_DEST)).unwrap(),
        Path::new(TEST_HELLO_WORLD_SOURCE)
    );
    assert_eq!(at.read(TEST_HELLO_WORLD_DEST), "Hello, World!\n");
}

// Recursively copying a tree that contains a symlink must not run chmod through
// the destination symlink cp just created. chmod() follows symlinks, so doing so
// would change the mode of the link target, which can live outside the copied
// tree. GNU cp leaves the target untouched.
// With --remove-destination onto a symlink, cp removes the link and creates a
// fresh regular file, so the final chmod must not be skipped based on the
// destination's pre-copy symlink state. GNU cp gives the new file the source
// mode masked by the umask (664 & ~022 = 644 here); skipping the chmod leaves
// it at the restrictive 0o600 creation mode (or at the raw cloned source mode
// on filesystems that copy via clonefile).
// A umask that strips the owner write bit (0o333 here) makes the freshly
// created destination read-only. The copy must keep using the fd from the
// creating open instead of re-opening the path for writing, which fails
// with EACCES and leaves an empty file behind (LP: #2164777).
// Same umask scenario without a clone attempt: on reflink-capable
// filesystems the test above succeeds via FICLONE and never reaches the
// fallback, so pin the plain and sparse copy paths explicitly.
// Regression for #14549: `cp -r` (without preserve) must apply the umask to
// directories it creates, matching GNU, instead of copying the source's mode.
// The umask alone never covers setuid/setgid, so a non-preserving `cp -r`
// must clear them on the directories it creates. The sticky bit survives.
// When --reflink=always fails, GNU cp removes a destination it created
// itself but keeps a pre-existing (truncated) one. Only observable on
// filesystems without clone support; when the clone succeeds there is
// nothing to clean up.
#[test]
fn test_cp_arg_no_clobber() {
    let (at, mut ucmd) = at_and_ucmd!();
    ucmd.arg(TEST_HELLO_WORLD_SOURCE)
        .arg(TEST_HOW_ARE_YOU_SOURCE)
        .arg("--no-clobber")
        .arg("--debug")
        .succeeds()
        .stdout_contains("skipped 'how_are_you.txt'");

    assert_eq!(at.read(TEST_HOW_ARE_YOU_SOURCE), "How are you?\n");
}

#[test]
fn test_cp_arg_no_clobber_inferred_arg() {
    let (at, mut ucmd) = at_and_ucmd!();
    ucmd.arg(TEST_HELLO_WORLD_SOURCE)
        .arg(TEST_HOW_ARE_YOU_SOURCE)
        .arg("--no-clob")
        .arg("--debug")
        .succeeds()
        .stdout_contains("skipped 'how_are_you.txt'");

    assert_eq!(at.read(TEST_HOW_ARE_YOU_SOURCE), "How are you?\n");
}

#[test]
fn test_cp_arg_no_clobber_twice() {
    let scene = TestScenario::new(util_name!());
    let at = &scene.fixtures;

    at.touch(TEST_HELLO_WORLD_SOURCE);
    scene
        .ucmd()
        .arg("--no-clobber")
        .arg(TEST_HELLO_WORLD_SOURCE)
        .arg(TEST_HELLO_WORLD_DEST)
        .arg("--debug")
        .succeeds()
        .no_stderr();

    assert_eq!(at.read(TEST_HELLO_WORLD_SOURCE), "");

    at.append(TEST_HELLO_WORLD_SOURCE, "some-content");
    scene
        .ucmd()
        .arg("--no-clobber")
        .arg(TEST_HELLO_WORLD_SOURCE)
        .arg(TEST_HELLO_WORLD_DEST)
        .arg("--debug")
        .succeeds()
        .stdout_contains(format!(
            "skipped '{TEST_HELLO_WORLD_DEST}'"
        ));

    assert_eq!(at.read(TEST_HELLO_WORLD_SOURCE), "some-content");
    // Should be empty as the "no-clobber" should keep
    // the previous version
    assert_eq!(at.read(TEST_HELLO_WORLD_DEST), "");
}

#[test]
fn test_cp_arg_force() {
    let (at, mut ucmd) = at_and_ucmd!();

    // create dest without write permissions
    let mut permissions = at
        .make_file(TEST_HELLO_WORLD_DEST)
        .metadata()
        .unwrap()
        .permissions();
    permissions.set_readonly(true);
    set_permissions(at.plus(TEST_HELLO_WORLD_DEST), permissions)
        .unwrap();

    ucmd.arg(TEST_HELLO_WORLD_SOURCE)
        .arg("--force")
        .arg(TEST_HELLO_WORLD_DEST)
        .succeeds();

    assert_eq!(at.read(TEST_HELLO_WORLD_DEST), "Hello, World!\n");
}

#[rstest]
#[case::short(&["-b"], Some("~"))]
#[case::combined_short_flags(&["-vbL"], Some("~"))]
#[case::long(&["--backup"], Some("~"))]
#[case::empty_value(&["--backup="], Some("~"))]
#[case::suffix(&["-b", "--suffix", ".bak"], Some(".bak"))]
#[case::suffix_implies_backup(&["--suffix", ".bak"], Some(".bak"))]
#[case::suffix_hyphen_value(&["-b", "--suffix", "-v"], Some("-v"))]
#[case::empty_suffix_nil(&["--backup=nil", "--suffix="], Some("~"))]
#[case::empty_suffix_long(&["--backup", "--suffix="], Some("~"))]
#[case::numbered_t(&["--backup=t"], Some(".~1~"))]
#[case::numbered(&["--backup=numbered"], Some(".~1~"))]
#[case::existing(&["--backup=existing"], Some("~"))]
#[case::nil(&["--backup=nil"], Some("~"))]
#[case::simple(&["--backup=simple"], Some("~"))]
#[case::never(&["--backup=never"], Some("~"))]
#[case::none(&["--backup=none"], None)]
#[case::off(&["--backup=off"], None)]
fn test_cp_backup_control(
    #[case] args: &[&str],
    #[case] backup_suffix: Option<&str>,
) {
    let (at, mut ucmd) = at_and_ucmd!();

    ucmd.arg(TEST_HELLO_WORLD_SOURCE)
        .args(args)
        .arg(TEST_HOW_ARE_YOU_SOURCE)
        .succeeds()
        .no_stderr();

    assert_eq!(at.read(TEST_HOW_ARE_YOU_SOURCE), "Hello, World!\n");
    match backup_suffix {
        Some(suffix) => assert_eq!(
            at.read(format!("{TEST_HOW_ARE_YOU_SOURCE}{suffix}")),
            "How are you?\n"
        ),
        None => assert!(
            !at.file_exists(format!("{TEST_HOW_ARE_YOU_SOURCE}~"))
        ),
    }
}

#[rstest]
#[case::simple(&["-vb"], " (backup: 'b~')")]
#[case::numbered(&["-v", "--backup=numbered"], " (backup: 'b.~1~')")]
#[case::suffix(&["-vb", "-S", ".bak"], " (backup: 'b.bak')")]
#[case::off(&["-v", "--backup=off"], "")]
fn test_cp_verbose_backup(
    #[case] args: &[&str],
    #[case] backup: &str,
) {
    let (at, mut ucmd) = at_and_ucmd!();
    at.write("a", "new");
    at.write("b", "old");

    ucmd.args(args)
        .args(&["a", "b"])
        .succeeds()
        .stdout_only(format!("'a' -> 'b'{backup}\n"));
}

#[test]
fn test_cp_arg_backup_with_dest_a_symlink() {
    let (at, mut ucmd) = at_and_ucmd!();
    let source = "source";
    let source_content = "content";
    let symlink = "symlink";
    let original = "original";
    let backup = "symlink~";

    at.write(source, source_content);
    at.write(original, "original");
    at.symlink_file(original, symlink);

    ucmd.arg("-b")
        .arg(source)
        .arg(symlink)
        .succeeds();

    assert!(!at.symlink_exists(symlink));
    assert_eq!(source_content, at.read(symlink));
    assert!(at.symlink_exists(backup));
    assert_eq!(original, at.resolve_link(backup));
}

#[test]
fn test_cp_arg_backup_with_dest_a_symlink_to_source() {
    let (at, mut ucmd) = at_and_ucmd!();
    let source = "source";
    let source_content = "content";
    let symlink = "symlink";
    let backup = "symlink~";

    at.write(source, source_content);
    at.symlink_file(source, symlink);

    ucmd.arg("-b")
        .arg(source)
        .arg(symlink)
        .succeeds();

    assert!(!at.symlink_exists(symlink));
    assert_eq!(source_content, at.read(symlink));
    assert!(at.symlink_exists(backup));
    assert_eq!(source, at.resolve_link(backup));
}

#[test]
fn test_cp_custom_backup_suffix_via_env() {
    let (at, mut ucmd) = at_and_ucmd!();
    let suffix = "super-suffix-of-the-century";

    ucmd.arg("-b")
        .env("SIMPLE_BACKUP_SUFFIX", suffix)
        .arg(TEST_HELLO_WORLD_SOURCE)
        .arg(TEST_HOW_ARE_YOU_SOURCE)
        .succeeds()
        .no_stderr();

    assert_eq!(at.read(TEST_HOW_ARE_YOU_SOURCE), "Hello, World!\n");
    assert_eq!(
        at.read(format!("{TEST_HOW_ARE_YOU_SOURCE}{suffix}")),
        "How are you?\n"
    );
}

#[rstest]
#[case::existing("--backup=existing")]
#[case::nil("--backup=nil")]
fn test_cp_numbered_if_existing_backup(#[case] backup_arg: &str) {
    let (at, mut ucmd) = at_and_ucmd!();
    let existing_backup = &format!("{TEST_HOW_ARE_YOU_SOURCE}.~1~");
    at.touch(existing_backup);

    ucmd.arg(backup_arg)
        .arg(TEST_HELLO_WORLD_SOURCE)
        .arg(TEST_HOW_ARE_YOU_SOURCE)
        .succeeds()
        .no_stderr();

    assert!(at.file_exists(TEST_HOW_ARE_YOU_SOURCE));
    assert!(at.file_exists(existing_backup));
    assert_eq!(
        at.read(format!("{TEST_HOW_ARE_YOU_SOURCE}.~2~")),
        "How are you?\n"
    );
}

#[test]
fn test_cp_backup_simple_protect_source() {
    let (at, mut ucmd) = at_and_ucmd!();
    let source = format!("{TEST_HELLO_WORLD_SOURCE}~");
    at.touch(&source);
    ucmd.arg("--backup=simple")
        .arg(&source)
        .arg(TEST_HELLO_WORLD_SOURCE)
        .fails()
        .stderr_only(format!(
            "cp: backing up '{TEST_HELLO_WORLD_SOURCE}' might destroy source;  '{source}' not copied\n",
        ));

    assert_eq!(at.read(TEST_HELLO_WORLD_SOURCE), "Hello, World!\n");
    assert_eq!(at.read(&source), "");
}

#[rstest]
#[case::backup(&["-b"])]
#[case::remove_destination(&["-b", "--remove-destination"])]
fn test_cp_backup_into_source_directory(#[case] flags: &[&str]) {
    let (at, mut ucmd) = at_and_ucmd!();
    let files = [("a.txt", "A2", "A1"), ("b.txt", "B2", "B1")];
    for (name, current, previous) in files {
        at.write(name, current);
        at.write(format!("{name}~"), previous);
    }

    let result = ucmd
        .args(flags)
        .args(&["a.txt", "b.txt", "."])
        .fails_with_code(1);

    for (name, current, previous) in files {
        let dest = path!(".", name);
        result.stderr_contains(format!(
            "'{name}' and {} are the same file",
            dest.quote()
        ));
        assert_eq!(at.read(name), current);
        assert_eq!(at.read(format!("{name}~")), previous);
    }
}

#[test]
// Android denies hard links on the filesystem backing the test directory, so
// the setup cannot be built there; see the mv analogue.
fn test_cp_backup_simple_allows_hardlink_under_another_name() {
    // `other` shares an inode with the backup path but is not named after it,
    // so the backup rename cannot clobber it. GNU copies this happily.
    let (at, mut ucmd) = at_and_ucmd!();
    let backup = &format!("{TEST_HELLO_WORLD_SOURCE}~");
    at.write(backup, "backup content");
    at.hard_link(backup, "other");

    ucmd.arg("--backup=simple")
        .arg("other")
        .arg(TEST_HELLO_WORLD_SOURCE)
        .succeeds()
        .no_stderr();

    assert_eq!(at.read(TEST_HELLO_WORLD_SOURCE), "backup content");
}

#[test]
fn test_cp_backup_simple_protect_source_regardless_of_spelling() {
    // The guard compares files, not the strings naming them.
    let (at, mut ucmd) = at_and_ucmd!();
    let source = &format!("{TEST_HELLO_WORLD_SOURCE}~");
    at.write(source, "source content");

    ucmd.arg("--backup=simple")
        .arg(format!("./{source}"))
        .arg(TEST_HELLO_WORLD_SOURCE)
        .fails()
        .stderr_contains("might destroy source");

    assert_eq!(at.read(source), "source content");
}

#[test]
fn test_cp_backup_numbered_allows_source_named_like_backup() {
    // A numbered backup never reuses an existing name, so nothing is at risk.
    let (at, mut ucmd) = at_and_ucmd!();
    let source = &format!("{TEST_HELLO_WORLD_SOURCE}~");
    at.write(source, "source content");

    ucmd.arg("--backup=numbered")
        .arg(source)
        .arg(TEST_HELLO_WORLD_SOURCE)
        .succeeds();

    assert_eq!(at.read(source), "source content");
    assert_eq!(at.read(TEST_HELLO_WORLD_SOURCE), "source content");
}

#[test]
fn test_cp_backup_no_clobber_conflicting_options() {
    new_ucmd!()
        .arg("--backup")
        .arg("--no-clobber")
        .arg(TEST_HELLO_WORLD_SOURCE)
        .arg(TEST_HOW_ARE_YOU_SOURCE)
        .fails()
        .usage_error("options --backup and --no-clobber are mutually exclusive");
}

#[test]
fn test_cp_deref_conflicting_options() {
    new_ucmd!()
        .arg("-LP")
        .arg(TEST_COPY_TO_FOLDER)
        .arg(TEST_HELLO_WORLD_SOURCE)
        .fails();
}

#[test]
fn test_cp_deref() {
    let (at, mut ucmd) = at_and_ucmd!();

    let _r = symlink_file(
        TEST_HELLO_WORLD_SOURCE,
        at.subdir
          .join(TEST_HELLO_WORLD_SOURCE_SYMLINK),
    );
    //using -L option
    ucmd.arg("-L")
        .arg(TEST_HELLO_WORLD_SOURCE)
        .arg(TEST_HELLO_WORLD_SOURCE_SYMLINK)
        .arg(TEST_COPY_TO_FOLDER)
        .succeeds();

    let path_to_new_symlink = at
        .subdir
        .join(TEST_COPY_TO_FOLDER)
        .join(TEST_HELLO_WORLD_SOURCE_SYMLINK);
    // unlike -P/--no-deref, we expect a file, not a link
    assert!(
        at.file_exists(
            path_to_new_symlink
                .clone()
                .into_os_string()
                .into_string()
                .unwrap()
        )
    );
    // Check the content of the destination file that was copied.
    assert_eq!(at.read(TEST_COPY_TO_FOLDER_FILE), "Hello, World!\n");
    let path_to_check = path_to_new_symlink.to_str().unwrap();
    assert_eq!(at.read(path_to_check), "Hello, World!\n");
}

#[test]
fn test_cp_no_deref() {
    let (at, mut ucmd) = at_and_ucmd!();

    let _r = symlink_file(
        TEST_HELLO_WORLD_SOURCE,
        at.subdir
          .join(TEST_HELLO_WORLD_SOURCE_SYMLINK),
    );
    //using -P option
    ucmd.arg("-P")
        .arg(TEST_HELLO_WORLD_SOURCE)
        .arg(TEST_HELLO_WORLD_SOURCE_SYMLINK)
        .arg(TEST_COPY_TO_FOLDER)
        .succeeds();

    let path_to_new_symlink = at
        .subdir
        .join(TEST_COPY_TO_FOLDER)
        .join(TEST_HELLO_WORLD_SOURCE_SYMLINK);
    assert!(
        at.is_symlink(
            path_to_new_symlink
                .clone()
                .into_os_string()
                .into_string()
                .unwrap()
        )
    );
    // Check the content of the destination file that was copied.
    assert_eq!(at.read(TEST_COPY_TO_FOLDER_FILE), "Hello, World!\n");
    let path_to_check = path_to_new_symlink.to_str().unwrap();
    assert_eq!(at.read(path_to_check), "Hello, World!\n");
}

#[test]
fn test_cp_no_deref_link_onto_link() {
    let (at, mut ucmd) = at_and_ucmd!();

    at.copy(TEST_HELLO_WORLD_SOURCE, TEST_HELLO_WORLD_DEST);

    let _r = symlink_file(
        TEST_HELLO_WORLD_SOURCE,
        at.subdir
          .join(TEST_HELLO_WORLD_SOURCE_SYMLINK),
    );

    let _r = symlink_file(
        TEST_HELLO_WORLD_DEST,
        at.subdir
          .join(TEST_HELLO_WORLD_DEST_SYMLINK),
    );

    ucmd.arg("-P")
        .arg(TEST_HELLO_WORLD_SOURCE_SYMLINK)
        .arg(TEST_HELLO_WORLD_DEST_SYMLINK)
        .succeeds();

    // Ensure that the target of the destination was not modified.
    assert!(
        !at.symlink_metadata(TEST_HELLO_WORLD_DEST)
           .file_type()
           .is_symlink()
    );
    assert!(
        at.symlink_metadata(TEST_HELLO_WORLD_DEST_SYMLINK)
          .file_type()
          .is_symlink()
    );
    assert_eq!(
        at.read(TEST_HELLO_WORLD_DEST_SYMLINK),
        "Hello, World!\n"
    );
}

#[test]
fn test_cp_strip_trailing_slashes() {
    let (at, mut ucmd) = at_and_ucmd!();

    //using --strip-trailing-slashes option
    ucmd.arg("--strip-trailing-slashes")
        .arg(format!("{TEST_HELLO_WORLD_SOURCE}/"))
        .arg(TEST_HELLO_WORLD_DEST)
        .succeeds();

    // Check the content of the destination file that was copied.
    assert_eq!(at.read(TEST_HELLO_WORLD_DEST), "Hello, World!\n");
}

#[test]
fn test_cp_parents() {
    let (at, mut ucmd) = at_and_ucmd!();

    ucmd.arg("--parents")
        .arg(TEST_COPY_FROM_FOLDER_FILE)
        .arg(TEST_COPY_TO_FOLDER)
        .succeeds();

    assert_eq!(
        at.read(format!(
            "{TEST_COPY_TO_FOLDER}/{TEST_COPY_FROM_FOLDER_FILE}"
        )),
        "Hello, World!\n"
    );
}

#[test]
fn test_cp_parents_multiple_files() {
    let (at, mut ucmd) = at_and_ucmd!();

    ucmd.arg("--parents")
        .arg(TEST_COPY_FROM_FOLDER_FILE)
        .arg(TEST_HOW_ARE_YOU_SOURCE)
        .arg(TEST_COPY_TO_FOLDER)
        .succeeds();

    assert_eq!(
        at.read(format!(
            "{TEST_COPY_TO_FOLDER}/{TEST_COPY_FROM_FOLDER_FILE}"
        )),
        "Hello, World!\n"
    );
    assert_eq!(
        at.read(format!(
            "{TEST_COPY_TO_FOLDER}/{TEST_HOW_ARE_YOU_SOURCE}"
        )),
        "How are you?\n"
    );
}

#[test]
fn test_cp_parents_dest_not_directory() {
    new_ucmd!()
        .arg("--parents")
        .arg(TEST_COPY_FROM_FOLDER_FILE)
        .arg(TEST_HELLO_WORLD_DEST)
        .fails()
        .stderr_contains(
            "with --parents, the destination must be a directory",
        );
}

#[test]
fn test_cp_parents_with_permissions_copy_file() {
    let (at, mut ucmd) = at_and_ucmd!();

    let dir = "dir";
    let file = "p1/p2/file";

    at.mkdir(dir);
    at.mkdir_all("p1/p2");
    at.touch(file);

    ucmd.arg("-p")
        .arg("--parents")
        .arg(file)
        .arg(dir)
        .succeeds();

}

#[test]
fn test_cp_parents_with_permissions_copy_dir() {
    let (at, mut ucmd) = at_and_ucmd!();

    let dir1 = "dir";
    let dir2 = "p1/p2";
    let file = "p1/p2/file";

    at.mkdir(dir1);
    at.mkdir_all(dir2);
    at.touch(file);

    ucmd.arg("-p")
        .arg("--parents")
        .arg("-r")
        .arg(dir2)
        .arg(dir1)
        .succeeds();

}

#[test]
fn test_cp_parents_failed_source_creates_nothing() {
    let (at, mut ucmd) = at_and_ucmd!();
    at.touch("f");
    at.mkdir("d");
    ucmd.args(&["--parents", "f/g", "missing/x", "d"])
        .fails();
    assert!(!at.dir_exists("d/f"));
    assert!(!at.dir_exists("d/missing"));
}

#[test]
fn test_cp_preserve_no_args() {
    let (at, mut ucmd) = at_and_ucmd!();
    let src_file = "a";
    let dst_file = "b";

    // Prepare the source file
    at.touch(src_file);

    // Copy
    ucmd.arg(src_file)
        .arg(dst_file)
        .arg("--preserve")
        .succeeds();

}

#[test]
fn test_cp_preserve_no_args_before_opts() {
    let (at, mut ucmd) = at_and_ucmd!();
    let src_file = "a";
    let dst_file = "b";

    // Prepare the source file
    at.touch(src_file);

    // Copy
    ucmd.arg("--preserve")
        .arg(src_file)
        .arg(dst_file)
        .succeeds();

}

#[test]
fn test_cp_preserve_all() {
    for argument in ["--preserve=all", "--preserve=al"] {
        let (at, mut ucmd) = at_and_ucmd!();
        let src_file = "a";
        let dst_file = "b";

        // Prepare the source file
        at.touch(src_file);

        // TODO: create a destination that does not allow copying of xattr and context
        // Copy
        ucmd.arg(src_file)
            .arg(dst_file)
            .arg(argument)
            .succeeds();

    }
}

// GNU `cp -p` preserves mode, ownership, and timestamps but NOT xattrs.
// xattr preservation requires explicit `--preserve=xattr` or `-a`. See #9704.
#[test]
fn test_cp_preserve_link_parses() {
    // TODO: Also check whether --preserve=link did the right thing!
    for argument in [
        "--preserve=links",
        "--preserve=link",
        "--preserve=li",
        "--preserve=l",
    ] {
        new_ucmd!()
            .arg(argument)
            .arg(TEST_COPY_FROM_FOLDER_FILE)
            .arg(TEST_HELLO_WORLD_DEST)
            .succeeds()
            .no_output();
    }
}

#[test]
fn test_cp_preserve_invalid_rejected() {
    new_ucmd!()
        .arg("--preserve=invalid-value")
        .arg(TEST_COPY_FROM_FOLDER_FILE)
        .arg(TEST_HELLO_WORLD_DEST)
        .fails_with_code(1)
        .no_stdout();
}

#[test]
// android platform will causing stderr = cp: Permission denied (os error 13)
fn test_cp_preserve_links_case_1() {
    let (at, mut ucmd) = at_and_ucmd!();

    at.touch("a");
    at.hard_link("a", "b");
    at.mkdir("c");

    ucmd.arg("-d")
        .arg("a")
        .arg("b")
        .arg("c")
        .succeeds();

    assert!(at.dir_exists("c"));
    assert!(at.plus("c").join("a").exists());
    assert!(at.plus("c").join("b").exists());

}

#[test]
// android platform will causing stderr = cp: Permission denied (os error 13)
fn test_cp_preserve_links_case_2() {
    let (at, mut ucmd) = at_and_ucmd!();

    at.touch("a");
    at.symlink_file("a", "b");
    at.mkdir("c");

    ucmd.arg("--preserve=links")
        .arg("-R")
        .arg("-H")
        .arg("a")
        .arg("b")
        .arg("c")
        .succeeds();

    assert!(at.dir_exists("c"));
    assert!(at.plus("c").join("a").exists());
    assert!(at.plus("c").join("b").exists());

}

#[test]
// android platform will causing stderr = cp: Permission denied (os error 13)
fn test_cp_preserve_links_case_3() {
    let (at, mut ucmd) = at_and_ucmd!();

    at.mkdir("d");
    at.touch("d/a");
    at.symlink_file("d/a", "d/b");

    ucmd.arg("--preserve=links")
        .arg("-R")
        .arg("-L")
        .arg("d")
        .arg("c")
        .succeeds();

    assert!(at.dir_exists("c"));
    assert!(at.plus("c").join("a").exists());
    assert!(at.plus("c").join("b").exists());

}

#[test]
// android platform will causing stderr = cp: Permission denied (os error 13)
fn test_cp_preserve_links_case_4() {
    let (at, mut ucmd) = at_and_ucmd!();

    at.mkdir("d");
    at.touch("d/a");
    at.hard_link("d/a", "d/b");

    ucmd.arg("--preserve=links")
        .arg("-R")
        .arg("-L")
        .arg("d")
        .arg("c")
        .succeeds();

    assert!(at.dir_exists("c"));
    assert!(at.plus("c").join("a").exists());
    assert!(at.plus("c").join("b").exists());

}

#[test]
// android platform will causing stderr = cp: Permission denied (os error 13)
fn test_cp_preserve_links_case_5() {
    let (at, mut ucmd) = at_and_ucmd!();

    at.mkdir("d");
    at.touch("d/a");
    at.hard_link("d/a", "d/b");

    ucmd.arg("-dR")
        .arg("--no-preserve=links")
        .arg("d")
        .arg("c")
        .succeeds();

    assert!(at.dir_exists("c"));
    assert!(at.plus("c").join("a").exists());
    assert!(at.plus("c").join("b").exists());

}

#[test]
// android platform will causing stderr = cp: Permission denied (os error 13)
fn test_cp_preserve_links_case_6() {
    let (at, mut ucmd) = at_and_ucmd!();

    at.touch("a");
    at.hard_link("a", "b");
    at.mkdir("c");

    ucmd.arg("-d")
        .arg("a")
        .arg("b")
        .arg("c")
        .succeeds();

    assert!(at.dir_exists("c"));
    assert!(at.plus("c").join("a").exists());
    assert!(at.plus("c").join("b").exists());

}

#[test]
// android platform will causing stderr = cp: Permission denied (os error 13)
fn test_cp_preserve_links_case_7() {
    let (at, mut ucmd) = at_and_ucmd!();

    at.mkdir("src");
    at.touch("src/f");
    at.hard_link("src/f", "src/g");

    at.mkdir("dest");
    at.touch("dest/g");

    ucmd.arg("-n")
        .arg("--preserve=links")
        .arg("--debug")
        .arg("src/f")
        .arg("src/g")
        .arg("dest")
        .succeeds()
        .stdout_contains("skipped");

    assert!(at.dir_exists("dest"));
    assert!(at.plus("dest").join("f").exists());
    assert!(at.plus("dest").join("g").exists());
}

#[test]
// For now, disable the test on Windows. Symlinks aren't well support on Windows.
// It works on Unix for now and it works locally when run from a powershell
#[test]
// For now, disable the test on Windows. Symlinks aren't well support on Windows.
// It works on Unix for now and it works locally when run from a powershell
// `filetime::FileTime::from_last_{access,modification}_time` panics on WASI
// (the crate has no WASI-specific backend). `cp --preserve=timestamps` must
// instead read timestamps via `Metadata::accessed`/`modified` there. See
// `source_times` in src/uu/cp/src/cp.rs.
// WASI has no chmod syscall at all, so `fs::set_permissions` always fails
// with ENOSYS there. A plain recursive copy tries to match a freshly
// created destination directory's mode to the source's as a best-effort
// (not explicitly requested) preservation; `cp` must treat ENOSYS the same
// as EOPNOTSUPP and skip it silently instead of erroring out. See
// `is_enotsup_error` in src/uu/cp/src/cp.rs.
// Regression test for #14052: on macOS, `cp` used to call clonefile(2) unconditionally, so
// `--reflink=never` still cloned — and clonefile copies the source's metadata, including mtime.
// A real (non-clone) copy stamps the destination with its own mtime, so after `--reflink=never`
// the destination must NOT inherit the source's (old) mtime.
#[test]
fn test_cp_conflicting_update() {
    new_ucmd!()
        .arg("-b")
        .arg("--update=none")
        .arg("a")
        .arg("b")
        .fails()
        .stderr_contains("--backup is mutually exclusive with -n or --update=none-fail");
}

// When writing one file fails part-way, the rest of its data must not end up
// in the files copied after it.
// Regression test for https://github.com/uutils/coreutils/issues/12186
// `cp --sparse=always` should be supported on Windows (matching GNU), not
// rejected with "--sparse is only supported on linux".
#[test]
fn test_cp_sparse_always_windows() {
    use std::os::windows::fs::MetadataExt;
    const BUFFER_SIZE: usize = 4096 * 16 + 3;
    const FILE_ATTRIBUTE_SPARSE_FILE: u32 = 0x0000_0200;
    let (at, mut ucmd) = at_and_ucmd!();

    // A file with long runs of zeros: a candidate for sparse copying.
    let mut buf = vec![0; BUFFER_SIZE].into_boxed_slice();
    let bytes_to_touch = [buf.len() / 3, 2 * (buf.len() / 3)];
    for i in bytes_to_touch {
        buf[i] = b'x';
    }

    at.make_file("src_file1");
    at.write_bytes("src_file1", &buf);

    ucmd.args(&["--sparse=always", "src_file1", "dst_file_sparse"])
        .succeeds();

    // The copy must be byte-for-byte identical to the source...
    assert_eq!(
        at.read_bytes("dst_file_sparse")
          .into_boxed_slice(),
        buf
    );

    // ...and the destination must actually be flagged sparse (proving the
    // FSCTL_SET_SPARSE path ran rather than a plain copy). The temp dir used by
    // the test harness is on NTFS, which supports sparse files.
    assert_ne!(
        at.metadata("dst_file_sparse")
          .file_attributes()
            & FILE_ATTRIBUTE_SPARSE_FILE,
        0,
        "destination should have the sparse file attribute set"
    );
}

// Companion to the regression above: `cp --sparse=never` must also be accepted
// on Windows and produce a faithful, non-sparse copy (it was rejected by the
// same "--sparse is only supported on linux" error before #12186).
#[test]
fn test_cp_sparse_never_windows() {
    use std::os::windows::fs::MetadataExt;
    const BUFFER_SIZE: usize = 4096 * 4;
    const FILE_ATTRIBUTE_SPARSE_FILE: u32 = 0x0000_0200;
    let (at, mut ucmd) = at_and_ucmd!();

    let buf: [u8; BUFFER_SIZE] = [0; BUFFER_SIZE];
    at.make_file("src_file1");
    at.write_bytes("src_file1", &buf);

    ucmd.args(&[
        "--sparse=never",
        "src_file1",
        "dst_file_non_sparse",
    ])
        .succeeds();

    assert_eq!(at.read_bytes("dst_file_non_sparse"), buf);

    assert_eq!(
        at.metadata("dst_file_non_sparse")
          .file_attributes()
            & FILE_ATTRIBUTE_SPARSE_FILE,
        0,
        "destination must not be sparse with --sparse=never"
    );
}

// `--sparse=auto` (the default) must preserve an already-sparse source on Windows,
// matching GNU. Before this fix the default mode did a plain copy that dropped the
// source's holes. A non-sparse source must still copy plainly (no new holes).
#[test]
fn test_cp_sparse_auto_preserves_sparse_source_windows() {
    use std::os::windows::fs::MetadataExt;
    const FILE_ATTRIBUTE_SPARSE_FILE: u32 = 0x0000_0200;
    const BUFFER_SIZE: usize = 1024 * 1024;

    let scene = TestScenario::new(util_name!());
    let at = &scene.fixtures;

    // A 1 MiB file with data only near the start and end: a clear sparse candidate.
    let mut buf = vec![0u8; BUFFER_SIZE].into_boxed_slice();
    buf[1024] = b'x';
    buf[BUFFER_SIZE - 2048] = b'y';
    at.make_file("src");
    at.write_bytes("src", &buf);

    // Seed a genuinely sparse source via the already-supported --sparse=always.
    scene
        .ucmd()
        .args(&["--sparse=always", "src", "sparse_src"])
        .succeeds();
    assert_ne!(
        at.metadata("sparse_src")
          .file_attributes()
            & FILE_ATTRIBUTE_SPARSE_FILE,
        0,
        "precondition: seeded source should be sparse"
    );

    // Default mode is --sparse=auto: an already-sparse source must stay sparse.
    scene
        .ucmd()
        .args(&["sparse_src", "auto_dst"])
        .succeeds();
    assert_eq!(
        at.read_bytes("auto_dst")
          .into_boxed_slice(),
        buf,
        "auto copy must be byte-for-byte identical to the source"
    );
    assert_ne!(
        at.metadata("auto_dst")
          .file_attributes()
            & FILE_ATTRIBUTE_SPARSE_FILE,
        0,
        "--sparse=auto should preserve an already-sparse source"
    );

    // A non-sparse source copied with the default mode must NOT become sparse.
    at.make_file("plain_src");
    at.write_bytes("plain_src", &buf);
    scene
        .ucmd()
        .args(&["plain_src", "plain_dst"])
        .succeeds();
    assert_eq!(
        at.metadata("plain_dst")
          .file_attributes()
            & FILE_ATTRIBUTE_SPARSE_FILE,
        0,
        "--sparse=auto must not make a non-sparse source sparse"
    );
}

// `--reflink=auto` means "clone if possible, else plain copy" (GNU), so on
// Windows — which has no reflink support — it must fall back to a plain copy
// rather than fail.
#[test]
fn test_cp_reflink_auto_windows() {
    let (at, mut ucmd) = at_and_ucmd!();
    at.write("src", "hello");

    ucmd.args(&["--reflink=auto", "src", "dst"])
        .succeeds();

    assert_eq!(at.read("dst"), "hello");
}

// `--reflink=always` (and bare `--reflink`, which defaults to `always`) must
// still fail on Windows: cloning was explicitly required but is unsupported.
#[test]
fn test_cp_reflink_always_windows() {
    for argument in ["--reflink=always", "--reflink"] {
        let (at, mut ucmd) = at_and_ucmd!();
        at.write("src", "hello");

        ucmd.args(&[argument, "src", "dst"])
            .fails();
    }
}

// `--reflink=auto` means "clone if possible, else plain copy" (GNU); WASI has
// no reflink support, so `copy_on_write` (src/uu/cp/src/platform/other.rs)
// must fall back to a plain copy rather than fail.
// `--reflink=always` (and bare `--reflink`, which defaults to `always`) must
// still fail on WASI: cloning was explicitly required but is unsupported.
// `--debug` must report the sparse detection that actually happened: `zeros`
// when the sparse copy ran (the test temp dir is NTFS, which supports it).
#[test]
fn test_cp_debug_sparse_always_windows() {
    let (at, mut ucmd) = at_and_ucmd!();
    at.write("a", "hello");

    ucmd.args(&["--debug", "--sparse=always", "a", "b"])
        .succeeds()
        .stdout_contains(
            "copy offload: unsupported, reflink: unsupported, sparse detection: zeros",
        );
}

#[test]
fn test_copy_dir_symlink() {
    let (at, mut ucmd) = at_and_ucmd!();
    at.mkdir("dir");
    at.symlink_dir("dir", "dir-link");
    ucmd.args(&["-r", "dir-link", "copy"])
        .succeeds();
    assert_eq!(at.resolve_link("copy"), "dir");
}

#[test]
#[cfg(feature = "ln")]
fn test_copy_dir_with_symlinks() {
    let (at, mut ucmd) = at_and_ucmd!();
    at.mkdir("dir");
    at.make_file("dir/file");

    TestScenario::new("ln")
        .ucmd()
        .arg("-sr")
        .arg(at.subdir.join("dir/file"))
        .arg(at.subdir.join("dir/file-link"))
        .succeeds();

    ucmd.args(&["-r", "dir", "copy"])
        .succeeds();
    assert_eq!(at.resolve_link("copy/file-link"), "file");
}

#[test]
fn test_canonicalize_symlink() {
    let (at, mut ucmd) = at_and_ucmd!();
    at.mkdir("dir");
    at.touch(path!("dir", "file"));
    at.relative_symlink_file(
        path!("..", "dir", "file"),
        path!("dir", "file-ln"),
    );
    ucmd.arg("dir/file-ln")
        .arg(".")
        .succeeds()
        .no_output();
}

#[test]
fn test_copy_through_just_created_symlink() {
    for create_t in [true, false] {
        let (at, mut ucmd) = at_and_ucmd!();
        at.mkdir("a");
        at.mkdir("b");
        at.mkdir("c");
        let parent_t = path!("..", "t");
        let a_one = path!("a", "1");
        let b_one = path!("b", "1");

        at.relative_symlink_file(parent_t, a_one);
        at.write(b_one, "hello");
        if create_t {
            at.write("t", "world");
        }
        ucmd.arg("--no-dereference")
            .arg("a/1")
            .arg("b/1")
            .arg("c")
            .fails()
            .stderr_only(
                "cp: will not copy 'b/1' through just-created symlink 'c\\1'\n",
            );
        if create_t {
            assert_eq!(at.read("a/1"), "world");
        }
    }
}

#[test]
fn test_copy_through_dangling_symlink() {
    let (at, mut ucmd) = at_and_ucmd!();
    at.touch("file");
    at.symlink_file("nonexistent", "target");
    ucmd.arg("file")
        .arg("target")
        .fails()
        .stderr_only(
            "cp: not writing through dangling symlink 'target'\n",
        );
}

#[test]
fn test_copy_through_dangling_symlink_posixly_correct() {
    let (at, mut ucmd) = at_and_ucmd!();
    at.touch("file");
    at.write("file", "content");
    at.symlink_file("nonexistent", "target");
    ucmd.arg("file")
        .arg("target")
        .env("POSIXLY_CORRECT", "1")
        .succeeds();
    assert!(at.file_exists("nonexistent"));
    let contents = at.read("nonexistent");
    assert_eq!(contents, "content");
}

#[test]
fn test_copy_through_dangling_symlink_no_dereference() {
    let (at, mut ucmd) = at_and_ucmd!();
    at.symlink_file("no-such-file", "dangle");
    ucmd.arg("-P")
        .arg("dangle")
        .arg("d2")
        .succeeds()
        .no_output();
}

#[test]
fn test_cp_symlink_overwrite_detection() {
    let ts = TestScenario::new(util_name!());
    let at = &ts.fixtures;

    at.mkdir("good");
    at.mkdir("tmp");
    at.write("README", "file1");
    at.write("good/README", "file2");

    at.symlink_file("tmp/foo", "tmp/README");
    at.touch("tmp/foo");

    ts.ucmd()
      .arg("README")
      .arg("good/README")
      .arg("tmp")
      .fails()
      .stderr_only(
          "cp: will not copy 'good/README' through just-created symlink 'tmp\\README'\n",
      );
    let contents = at.read("tmp/foo");
    assert_eq!(contents, "file1");
}

#[test]
fn test_cp_dangling_symlink_inside_directory() {
    let ts = TestScenario::new(util_name!());
    let at = &ts.fixtures;

    at.mkdir("good");
    at.mkdir("tmp");
    at.write("README", "file1");
    at.write("good/README", "file2");

    at.symlink_file("foo", "tmp/README");

    ts.ucmd()
      .arg("README")
      .arg("good/README")
      .arg("tmp")
      .fails()
      .stderr_only(concat!(
          "cp: not writing through dangling symlink 'tmp\\README'\n",
          "cp: not writing through dangling symlink 'tmp\\README'\n",
      ));
}

/// Test for copying a dangling symbolic link and its permissions.
#[test]
fn test_copy_through_dangling_symlink_no_dereference_permissions() {
    let (at, mut ucmd) = at_and_ucmd!();
    //               target name    link name
    at.symlink_file("no-such-file", "dangle");
    // to check if access time and modification time didn't change
    sleep(Duration::from_millis(100));
    //          don't dereference the link
    //           |    copy permissions, too
    //           |      |    from the link
    //           |      |      |     to new file d2
    //           |      |      |        |
    //           V      V      V        V
    ucmd.args(&["-P", "-p", "dangle", "d2"])
        .succeeds()
        .no_output();
    assert!(at.symlink_exists("d2"), "symlink wasn't created");

    // `-p` means `--preserve=mode,ownership,timestamps`
}

#[test]
fn test_copy_through_dangling_symlink_no_dereference_2() {
    let (at, mut ucmd) = at_and_ucmd!();
    at.touch("file");
    at.symlink_file("nonexistent", "target");
    ucmd.args(&["-P", "file", "target"])
        .fails()
        .stderr_only(
            "cp: not writing through dangling symlink 'target'\n",
        );
}

#[test]
fn test_cp_link_backup() {
    let (at, mut ucmd) = at_and_ucmd!();
    at.touch("file2");
    ucmd.arg("-l")
        .arg("-b")
        .arg(TEST_HELLO_WORLD_SOURCE)
        .arg("file2")
        .succeeds();

    assert!(at.file_exists("file2~"));
    assert_eq!(at.read("file2"), "Hello, World!\n");
}

#[test]
fn test_dir_recursive_copy() {
    let scene = TestScenario::new(util_name!());
    let at = &scene.fixtures;

    at.mkdir_all("parent1/child");
    at.mkdir_all("parent2/child1/child2/child3");

    // case-1: copy parent1 -> parent1: should fail
    scene
        .ucmd()
        .arg("-R")
        .arg("parent1")
        .arg("parent1")
        .fails()
        .stderr_contains("cannot copy a directory");
    // case-2: copy parent1 -> parent1/child should fail
    scene
        .ucmd()
        .arg("-R")
        .arg("parent1")
        .arg("parent1/child")
        .fails()
        .stderr_contains("cannot copy a directory");
    // case-3: copy parent1/child -> parent2 should pass
    scene
        .ucmd()
        .arg("-R")
        .arg("parent1/child")
        .arg("parent2")
        .succeeds();
    // case-4: copy parent2/child1/ -> parent2/child1/child2/child3
    scene
        .ucmd()
        .arg("-R")
        .arg("parent2/child1/")
        .arg("parent2/child1/child2/child3")
        .fails()
        .stderr_contains("cannot copy a directory");
}

#[test]
fn test_cp_recursive_drive_root() {
    use std::process::Command;

    struct SubstDrive(String);

    impl Drop for SubstDrive {
        fn drop(&mut self) {
            let _ = Command::new("subst")
                .arg(&self.0)
                .arg("/D")
                .status();
        }
    }

    let scene = TestScenario::new(util_name!());
    let at = &scene.fixtures;
    at.mkdir_all("src/sub");
    at.write("src/id.dat", "root file");
    at.write("src/sub/x.txt", "nested file");

    let Some(drive) = (b'A'..=b'Z')
        .rev()
        .map(char::from)
        .find(|letter| !Path::new(&format!("{letter}:\\")).exists())
    else {
        println!(
            "No free drive letter available for subst; skipping test"
        );
        return;
    };
    let drive = format!("{drive}:");
    match Command::new("subst")
        .arg(&drive)
        .arg(at.plus("src"))
        .status()
    {
        Ok(status) if status.success() => {}
        result => {
            println!(
                "subst {drive} failed ({result:?}); skipping test"
            );
            return;
        }
    }
    let _subst_drive = SubstDrive(drive.clone());

    for (source, dest) in [
        (format!("{drive}/"), "dest_slash"),
        (format!("{drive}\\"), "dest_backslash"),
    ] {
        // The bug only shows when the destination directory already exists.
        at.mkdir(dest);
        scene
            .ucmd()
            .args(&["-r", &source, dest])
            .succeeds();
        assert_eq!(at.read(format!("{dest}/id.dat")), "root file");
        assert_eq!(
            at.read(format!("{dest}/sub/x.txt")),
            "nested file"
        );
    }
}

#[test]
fn test_cp_dir_vs_file() {
    new_ucmd!()
        .arg("-R")
        .arg(TEST_COPY_FROM_FOLDER)
        .arg(TEST_EXISTING_FILE)
        .fails()
        .stderr_only(format!(
            "cp: cannot overwrite non-directory '{TEST_EXISTING_FILE}' with directory '{TEST_COPY_FROM_FOLDER}'\n"
        ));
}

#[test]
fn test_cp_recursive_dest_subdir_is_file() {
    // A directory whose destination already exists as a file is reported
    // and left alone; the other entries are still copied.
    let (at, mut ucmd) = at_and_ucmd!();
    at.mkdir_all("src/sub");
    at.write("src/sub/x", "x");
    at.write("src/other", "other");
    at.mkdir_all("dst/src");
    at.write("dst/src/sub", "kept");

    let dest = path!("dst", "src", "sub");
    let source = path!("src", "sub");
    ucmd.args(&["-r", "src", "dst"])
        .fails()
        .stderr_only(format!(
            "cp: cannot overwrite non-directory '{}' with directory '{}'\n",
            dest.display(),
            source.display()
        ));
    assert_eq!(at.read("dst/src/sub"), "kept");
    assert_eq!(at.read("dst/src/other"), "other");
}

#[test]
fn test_cp_overriding_arguments() {
    let s = TestScenario::new(util_name!());
    s.fixtures.touch("file1");
    for (arg1, arg2) in [
}

#[test]
fn test_cp_link_and_symbolic_link_are_mutually_exclusive() {
    // GNU rejects the pair in either order instead of letting the last flag
    // win, because the two modes make different kinds of link.
    let ts = TestScenario::new(util_name!());
    let at = &ts.fixtures;
    at.touch("src");
    for args in [
        &["-s", "-l", "src", "dst"][..],
        &["-l", "-s", "src", "dst"],
    ] {
        ts.ucmd()
          .args(args)
          .fails()
          .usage_error("cannot make both hard and symbolic links");
        assert!(!at.file_exists("dst"));
    }
}

#[test]
fn test_copy_no_dereference_1() {
    let (at, mut ucmd) = at_and_ucmd!();
    at.mkdir("a");
    at.mkdir("b");
    at.write("a/foo", "bar");
    at.relative_symlink_file("../a/foo", "b/foo");
    ucmd.args(&["-P", "a/foo", "b"]).fails();
}

#[test]
fn test_abuse_existing() {
    let (at, mut ucmd) = at_and_ucmd!();
    at.mkdir("a");
    at.mkdir("b");
    at.mkdir("c");
    at.relative_symlink_file("../t", "a/1");
    at.write("b/1", "hello");
    at.relative_symlink_file("../t", "c/1");
    at.write("t", "i");
    ucmd.args(&["-dR", "a/1", "b/1", "c"])
        .fails()
        .stderr_contains(format!(
            "will not copy 'b/1' through just-created symlink 'c{}1'",
            "\\"
        ));
    assert_eq!(at.read("t"), "i");
}

#[test]
fn test_copy_same_symlink_no_dereference() {
    let (at, mut ucmd) = at_and_ucmd!();
    at.relative_symlink_file("t", "a");
    at.relative_symlink_file("t", "b");
    at.touch("t");
    ucmd.args(&["-d", "a", "b"]).succeeds();
}

#[test]
fn test_copy_same_symlink_no_dereference_dangling() {
    let (at, mut ucmd) = at_and_ucmd!();
    at.relative_symlink_file("t", "a");
    at.relative_symlink_file("t", "b");
    ucmd.args(&["-d", "a", "b"]).succeeds();
}

// TODO: enable for Android, when #3477 solved
#[test]
fn test_cp_parents_2() {
    let (at, mut ucmd) = at_and_ucmd!();
    at.mkdir_all("a/b");
    at.touch("a/b/c");
    at.mkdir("d");

    let expected_stdout =
        "a -> d\\a\na/b -> d\\a/b\n'a/b/c' -> 'd\\a/b/c'\n";
    ucmd.args(&["--verbose", "--parents", "a/b/c", "d"])
        .succeeds()
        .stdout_only(expected_stdout);
    assert!(at.file_exists("d/a/b/c"));
}

#[test]
fn test_cp_parents_2_link() {
    let (at, mut ucmd) = at_and_ucmd!();
    at.mkdir_all("a/b");
    at.touch("a/b/c");
    at.mkdir("d");
    at.relative_symlink_file("b", "a/link");

    let expected_stdout = "a -> d\\a\na/link -> d\\a/link\n'a/link/c' -> 'd\\a/link/c'\n";
    ucmd.args(&["--verbose", "--parents", "a/link/c", "d"])
        .succeeds()
        .stdout_only(expected_stdout);
    assert!(at.dir_exists("d/a/link"));
    assert!(!at.symlink_exists("d/a/link"));
    assert!(at.file_exists("d/a/link/c"));
}

#[test]
fn test_cp_parents_2_dir() {
    let (at, mut ucmd) = at_and_ucmd!();
    at.mkdir_all("a/b/c");
    at.mkdir("d");

    let expected_stdout =
        "a -> d\\a\na/b -> d\\a/b\n'a/b/c' -> 'd\\a/b\\c'\n";
    ucmd.args(&["--verbose", "-r", "--parents", "a/b/c", "d"])
        .succeeds()
        .stdout_only(expected_stdout);
    assert!(at.dir_exists("d/a/b/c"));
}

#[test]
fn test_cp_parents_2_deep_dir() {
    let (at, mut ucmd) = at_and_ucmd!();
    at.mkdir_all("a/b/c");
    at.mkdir_all("d/e");

    let expected_stdout =
        "a -> d/e\\a\na/b -> d/e\\a/b\n'a/b/c' -> 'd/e\\a/b\\c'\n";
    ucmd.args(&["--verbose", "-r", "--parents", "a/b/c", "d/e"])
        .succeeds()
        .stdout_only(expected_stdout);
    assert!(at.dir_exists("d/e/a/b/c"));
}

#[test]
fn test_cp_copy_symlink_contents_recursive() {
    let (at, mut ucmd) = at_and_ucmd!();
    at.mkdir("src-dir");
    at.mkdir("dest-dir");
    at.write("f", "f");
    at.relative_symlink_file("f", "slink");
    at.relative_symlink_file("no-file", &path!("src-dir", "slink"));
    ucmd.args(&["-H", "-R", "slink", "src-dir", "dest-dir"])
        .succeeds();
    assert!(at.dir_exists("src-dir"));
    assert!(at.dir_exists("dest-dir"));
    assert!(at.dir_exists(&path!("dest-dir", "src-dir")));
    let regular_file = path!("dest-dir", "slink");
    assert!(
        !at.symlink_exists(&regular_file)
            && at.file_exists(&regular_file)
    );
    assert_eq!(at.read(&regular_file), "f");
}

#[test]
fn test_cp_mode_symlink() {
    for from in ["file", "slink", "slink2"] {
        let (at, mut ucmd) = at_and_ucmd!();
        at.write("file", "f");
        at.relative_symlink_file("file", "slink");
        at.relative_symlink_file("slink", "slink2");
        ucmd.args(&["-s", "-L", from, "z"])
            .succeeds();
        assert!(at.symlink_exists("z"));
        assert_eq!(at.read_symlink("z"), from);
    }
}

// Android doesn't allow creating hard links
#[test]
fn test_cp_mode_hardlink() {
    for from in ["file", "slink", "slink2"] {
        let (at, mut ucmd) = at_and_ucmd!();
        at.write("file", "f");
        at.relative_symlink_file("file", "slink");
        at.relative_symlink_file("slink", "slink2");
        ucmd.args(&["--link", "-L", from, "z"])
            .succeeds();
        assert!(at.file_exists("z") && !at.symlink_exists("z"));
        assert_eq!(at.read("z"), "f");
        // checking that it's the same hard link
        at.append("z", "g");
        assert_eq!(at.read("file"), "fg");
    }
}

// Android doesn't allow creating hard links
#[test]
fn test_cp_mode_hardlink_no_dereference() {
    let (at, mut ucmd) = at_and_ucmd!();
    at.write("file", "f");
    at.relative_symlink_file("file", "slink");
    at.relative_symlink_file("slink", "slink2");
    ucmd.args(&["--link", "-P", "slink2", "z"])
        .succeeds();
    assert!(at.symlink_exists("z"));
    assert_eq!(at.read_symlink("z"), "slink");
}

#[test]
fn test_remove_destination_with_destination_being_relative_path_of_source()
{
    let (at, mut ucmd) = at_and_ucmd!();
    let source = "a";
    let dest = "./a";
    at.write(source, "hello");

    ucmd.args(&["--remove-destination", source, dest])
        .fails()
        .stderr_contains("are the same file");

    assert!(at.file_exists(source));
    assert_eq!(at.read(source), "hello");
}

#[test]
fn test_remove_destination_with_destination_being_a_symlink_to_source()
{
    let (at, mut ucmd) = at_and_ucmd!();
    let file = "file";
    let symlink = "symlink";

    at.touch(file);
    at.symlink_file(file, symlink);

    ucmd.args(&["--remove-destination", file, symlink])
        .succeeds();
    assert!(!at.symlink_exists(symlink));
    assert!(at.file_exists(file));
    assert!(at.file_exists(symlink));
}

#[test]
fn test_remove_destination_symbolic_link_loop() {
    let (at, mut ucmd) = at_and_ucmd!();
    at.symlink_file("loop", "loop");
    at.plus("loop");
    at.touch("f");
    ucmd.args(&["--remove-destination", "f", "loop"])
        .succeeds()
        .no_output();
    assert!(at.file_exists("loop"));
}

/// Test that copying a directory to itself is disallowed.
#[test]
fn test_copy_directory_to_itself_disallowed() {
    let (at, mut ucmd) = at_and_ucmd!();
    at.mkdir("d");

    let expected =
        "cp: cannot copy a directory, 'd', into itself, 'd\\d'\n";
    ucmd.args(&["-R", "d", "d"])
        .fails()
        .stderr_only(expected);
}

/// Test that copying a nested directory to itself is disallowed.
#[test]
fn test_copy_nested_directory_to_itself_disallowed() {
    let (at, mut ucmd) = at_and_ucmd!();
    at.mkdir("a");
    at.mkdir("a/b");
    at.mkdir("a/b/c");

    let expected = "cp: cannot copy a directory, 'a/b', into itself, 'a/b/c\\b'\n";
    ucmd.args(&["-R", "a/b", "a/b/c"])
        .fails()
        .stderr_only(expected);
}

/// Test that copying file to itself with backup fails.
#[test]
fn test_same_file_backup() {
    let (at, mut ucmd) = at_and_ucmd!();
    at.touch("f");
    ucmd.args(&["--backup", "f", "f"])
        .fails()
        .stderr_only("cp: 'f' and 'f' are the same file\n");
    assert!(!at.file_exists("f~"));
}

/// Test for preserving attributes of a hard link in a directory.
#[test]
fn test_preserve_hardlink_attributes_in_directory() {
    let (at, mut ucmd) = at_and_ucmd!();

    // The source directory tree.
    at.mkdir("src");
    at.touch("src/f");
    at.hard_link("src/f", "src/link");

    // The destination directory tree.
    //
    // The file `f` already exists, but the `link` does not.
    at.mkdir_all("dest/src");
    at.touch("dest/src/f");

    ucmd.args(&["-a", "src", "dest"])
        .succeeds()
        .no_output();

    // The hard link should now appear in the destination directory tree.
    //
    // A hard link should have the same inode as the target file.
    at.file_exists("dest/src/link");

}

#[test]
fn test_src_base_dot() {
    let ts = TestScenario::new(util_name!());
    let at = &ts.fixtures;
    at.mkdir("x");
    at.mkdir("y");
    ts.ucmd()
      .current_dir(at.plus("y"))
      .args(&["--verbose", "-r", "../x/.", "."])
      .succeeds()
      .no_output();
    assert!(!at.dir_exists("y/x"));
}

#[test]
fn test_cp_debug_default() {
    let expected = "copy offload: unsupported, reflink: unsupported, sparse detection: unsupported\n";

    let ts = TestScenario::new(util_name!());
    let at = &ts.fixtures;
    at.touch("a");

    ts.ucmd()
      .arg("--debug")
      .arg("a")
      .arg("b")
      .succeeds()
      .stdout_contains(expected);
}

#[test]
fn test_cp_debug_multiple_default() {
    let ts = TestScenario::new(util_name!());
    let at = &ts.fixtures;
    let dir = "dir";
    at.touch("a");
    at.touch("b");
    at.mkdir(dir);

    let result = ts
        .ucmd()
        .arg("--debug")
        .arg("a")
        .arg("b")
        .arg(dir)
        .succeeds();

    let expected = "copy offload: unsupported, reflink: unsupported, sparse detection: unsupported";

    // two files, two occurrences
    assert_eq!(
        result
            .stdout_str()
            .matches(expected)
            .count(),
        2
    );
}

#[test]
fn test_cp_debug_no_update() {
    let ts = TestScenario::new(util_name!());
    let at = &ts.fixtures;
    at.touch("a");
    at.touch("b");
    ts.ucmd()
      .arg("--debug")
      .arg("--update=none")
      .arg("a")
      .arg("b")
      .succeeds()
      .stdout_contains("skipped 'b'");
}

#[test]
fn test_cp_debug_sparse_auto() {
    let ts = TestScenario::new(util_name!());
    let at = &ts.fixtures;
    at.touch("a");

    ts.ucmd()
      .arg("--debug")
      .arg("--sparse=auto")
      .arg("a")
      .arg("b")
      .succeeds();

}

#[test]
fn test_cp_only_source_no_target() {
    let ts = TestScenario::new(util_name!());
    let at = &ts.fixtures;
    at.touch("a");
    ts.ucmd()
      .arg("a")
      .fails()
      .stderr_contains(format!(
          "missing destination file operand after {}",
          "a".quote()
      ));
}

#[test]
fn test_cp_dest_no_permissions() {
    let ts = TestScenario::new(util_name!());
    let at = &ts.fixtures;

    at.touch("valid.txt");
    at.touch("invalid_perms.txt");
    at.set_readonly("invalid_perms.txt");

    ts.ucmd()
      .args(&["valid.txt", "invalid_perms.txt"])
      .fails()
      .stderr_contains("invalid_perms.txt")
      .stderr_contains("denied");
}

/// Test readonly destination behavior in recursive directory copy
#[test]
fn test_cp_readonly_dest_recursive() {
    let ts = TestScenario::new(util_name!());
    let at = &ts.fixtures;

    at.mkdir("source_dir");
    at.mkdir("dest_dir");
    at.write("source_dir/file.txt", "source content");
    at.write("dest_dir/file.txt", "original content");
    at.set_readonly("dest_dir/file.txt");

    ts.ucmd()
      .args(&["-r", "source_dir", "dest_dir"])
      .succeeds();

    assert_eq!(at.read("dest_dir/file.txt"), "original content");
}

/// Test copying to readonly file when another file exists
#[test]
fn test_cp_readonly_dest_with_existing_file() {
    let ts = TestScenario::new(util_name!());
    let at = &ts.fixtures;

    at.write("source.txt", "source content");
    at.write("readonly_dest.txt", "original content");
    at.write("other_file.txt", "other content");
    at.set_readonly("readonly_dest.txt");

    ts.ucmd()
      .args(&["source.txt", "readonly_dest.txt"])
      .fails()
      .stderr_contains("readonly_dest.txt")
      .stderr_contains("denied");

    assert_eq!(at.read("readonly_dest.txt"), "original content");
    assert_eq!(at.read("other_file.txt"), "other content");
}

/// Test readonly source file (should work fine)
#[test]
fn test_cp_readonly_source() {
    let ts = TestScenario::new(util_name!());
    let at = &ts.fixtures;

    at.write("readonly_source.txt", "source content");
    at.write("dest.txt", "dest content");
    at.set_readonly("readonly_source.txt");

    ts.ucmd()
      .args(&["readonly_source.txt", "dest.txt"])
      .succeeds();

    assert_eq!(at.read("dest.txt"), "source content");
}

/// Test readonly source and destination (should fail)
#[test]
fn test_cp_readonly_source_and_dest() {
    let ts = TestScenario::new(util_name!());
    let at = &ts.fixtures;

    at.write("readonly_source.txt", "source content");
    at.write("readonly_dest.txt", "original content");
    at.set_readonly("readonly_source.txt");
    at.set_readonly("readonly_dest.txt");

    ts.ucmd()
      .args(&["readonly_source.txt", "readonly_dest.txt"])
      .fails()
      .stderr_contains("readonly_dest.txt")
      .stderr_contains("denied");

    assert_eq!(at.read("readonly_dest.txt"), "original content");
}

#[test]
fn test_cp_attributes_only_same_file() {
    let (at, mut ucmd) = at_and_ucmd!();
    let file = "a";

    at.touch(file);

    ucmd.arg("--attributes-only")
        .arg(file)
        .arg(file)
        .fails_with_code(1)
        .stderr_contains(format!(
            "'{file}' and '{file}' are the same file"
        ));
}

#[test]
fn test_cp_attributes_only_same_file_dot_path() {
    let (at, mut ucmd) = at_and_ucmd!();
    let file = "a";

    at.touch(file);

    ucmd.arg("--attributes-only")
        .arg(file)
        .arg("./a")
        .fails_with_code(1)
        .stderr_contains(format!(
            "'{file}' and './{file}' are the same file"
        ));
}

#[test]
fn test_cp_seen_file() {
    let ts = TestScenario::new(util_name!());
    let at = &ts.fixtures;

    at.mkdir("a");
    at.mkdir("b");
    at.mkdir("c");
    at.write("a/f", "a");
    at.write("b/f", "b");

    let result = ts
        .ucmd()
        .arg("a/f")
        .arg("b/f")
        .arg("c")
        .fails();

    assert!(result.stderr_str().contains(
        "will not overwrite just-created 'c\\f' with 'b/f'"
    ));

    assert!(at.plus("c").join("f").exists());

    ts.ucmd()
      .arg("--backup=numbered")
      .arg("a/f")
      .arg("b/f")
      .arg("c")
      .succeeds();
    assert!(at.plus("c").join("f").exists());
    assert!(at.plus("c").join("f.~1~").exists());
}

#[test]
fn test_cp_path_ends_with_terminator() {
    let ts = TestScenario::new(util_name!());
    let at = &ts.fixtures;
    at.mkdir("a");
    ts.ucmd()
      .arg("-r")
      .arg("-T")
      .arg("a")
      .arg("e/")
      .succeeds();
}

#[test]
fn test_cp_no_such() {
    let ts = TestScenario::new(util_name!());
    let at = &ts.fixtures;
    at.touch("b");
    ts.ucmd()
      .arg("b")
      .arg("no-such/")
      .fails()
      .stderr_is("cp: 'no-such/' is not a directory\n");
}

// A file that stats as zero-sized but still returns data (/proc entries)
// is probed for content by reading from it. The copy reuses that same
// descriptor, so it has to start over at offset 0 -- otherwise everything
// the probe consumed is dropped and the destination ends up empty. The
// --debug tests above only look at the reported strategy, not the bytes.
#[test]
fn test_cp_force_remove_destination_attributes_only_with_symlink() {
    let scene = TestScenario::new(util_name!());
    let at = &scene.fixtures;

    at.write("file1", "1");
    at.write("file2", "2");
    at.symlink_file("file1", "sym1");

    scene
        .ucmd()
        .args(&[
            "-a",
            "--remove-destination",
            "--attributes-only",
            "sym1",
            "file2",
        ])
        .succeeds();

    assert!(
        at.symlink_exists("file2"),
        "file2 is not a symbolic link as expected"
    );

    assert_eq!(
        at.read("file1"),
        at.read("file2"),
        "Contents of file1 and file2 do not match"
    );
}

#[test]
fn test_cp_no_dereference_attributes_only_with_symlink() {
    let scene = TestScenario::new(util_name!());
    let at = &scene.fixtures;
    at.write("file1", "1");
    at.write("file2", "2");
    at.write("file2.exp", "2");
    at.symlink_file("file1", "sym1");

    let result = scene
        .ucmd()
        .args(&[
            "--no-dereference",
            "--attributes-only",
            "sym1",
            "file2",
        ])
        .fails();

    assert_eq!(result.code(), 1, "cp command did not fail");

    assert_eq!(
        at.read("file2"),
        at.read("file2.exp"),
        "file2 content does not match expected"
    );
}

// the following tests are for how the cp should behave when the source is a symlink
// and link option is given
// The cp command might create directories with excessively permissive permissions temporarily,
// which could be problematic if we aim to preserve ownership or mode. For example, when
// copying a directory, the destination directory could temporarily be setgid on some filesystems.
// This temporary setgid status could grant access to other users who share the same group
// ownership as the newly created directory. To mitigate this issue, when creating a directory we
// disable these excessive permissions.
#[test]
// when -d and -a are overridden with --preserve or --no-preserve make sure that it only
// overrides attributes not other flags like -r or --no_deref implied in -a and -d.
fn test_preserve_attrs_overriding_1() {
    const FILE: &str = "file";
    const SYMLINK: &str = "symlink";
    const DEST: &str = "dest";
    for f in ["-d", "-a"] {
        let scene = TestScenario::new(util_name!());
        let at = &scene.fixtures;
        at.make_file(FILE);
        at.symlink_file(FILE, SYMLINK);
        scene
            .ucmd()
            .args(&[f, "--no-preserve=all", SYMLINK, DEST])
            .succeeds();
        at.symlink_exists(DEST);
    }
}

#[test]
fn test_copy_symlink_overwrite() {
    let (at, mut ucmd) = at_and_ucmd!();
    at.mkdir("a");
    at.mkdir("b");
    at.mkdir("c");

    at.write("t", "hello");

    let parent_t = &path!("..", "t");
    let a_one = path!("a", "1");
    let b_one = path!("b", "1");
    at.relative_symlink_file(parent_t, a_one);
    at.relative_symlink_file(parent_t, b_one);

    ucmd.arg("--no-dereference")
        .arg("a/1")
        .arg("b/1")
        .arg("c")
        .fails()
        .stderr_only(
            "cp: will not overwrite just-created 'c\\1' with 'b/1'\n",
        );
}

#[test]
fn test_symlink_mode_overwrite() {
    let (at, mut ucmd) = at_and_ucmd!();
    at.mkdir("a");
    at.mkdir("b");

    at.write("a/t", "hello");
    at.write("b/t", "hello");

    ucmd.arg("-s")
        .arg("a\\t")
        .arg("b\\t")
        .arg(".")
        .fails()
        .stderr_only("cp: will not overwrite just-created '.\\t' with 'b\\t'\n");

    assert_eq!(at.read(".\\t"), "hello");
}

// make sure that cp backup dest symlink before removing it.
#[test]
fn test_cp_with_options_backup_and_rem_when_dest_is_symlink() {
    let scene = TestScenario::new(util_name!());
    let at = &scene.fixtures;
    at.write("file", "xyz");
    at.mkdir("inner_dir");
    at.write("inner_dir/inner_file", "abc");
    at.relative_symlink_file("inner_file", "inner_dir/sl");
    scene
        .ucmd()
        .args(&["-b", "--rem", "file", "inner_dir/sl"])
        .succeeds();
    assert!(at.file_exists("inner_dir/inner_file"));
    assert_eq!(at.read("inner_dir/inner_file"), "abc");
    assert!(at.symlink_exists("inner_dir/sl~"));
    assert!(!at.symlink_exists("inner_dir/sl"));
    assert_eq!(at.read("inner_dir/sl"), "xyz");
}

#[test]
fn test_cp_single_file() {
    let (_at, mut ucmd) = at_and_ucmd!();
    ucmd.arg(TEST_HELLO_WORLD_SOURCE)
        .fails_with_code(1)
        .stderr_contains("missing destination file");
}

#[test]
fn test_cp_no_file() {
    let (_at, mut ucmd) = at_and_ucmd!();
    ucmd.fails_with_code(1).stderr_contains(
        "error: the following required arguments were not provided:",
    );
}

#[test]
fn test_cp_update_older_interactive_prompt_yes() {
    let (at, mut ucmd) = at_and_ucmd!();
    let old_file = "old";
    let new_file = "new";

    let f = at.make_file(old_file);
    f.set_modified(std::time::UNIX_EPOCH)
     .unwrap();
    at.touch(new_file);

    ucmd.args(&["-i", "-v", "--update=older", new_file, old_file])
        .pipe_in("Y\n")
        .stderr_to_stdout()
        .succeeds()
        .stdout_is("cp: overwrite 'old'? 'new' -> 'old'\n");
}

#[test]
fn test_cp_update_older_interactive_prompt_no() {
    let (at, mut ucmd) = at_and_ucmd!();
    let old_file = "old";
    let new_file = "new";

    let f = at.make_file(old_file);
    f.set_modified(std::time::UNIX_EPOCH)
     .unwrap();
    at.touch(new_file);

    ucmd.args(&["-i", "-v", "--update=older", new_file, old_file])
        .pipe_in("N\n")
        .stderr_to_stdout()
        .fails()
        .stdout_is("cp: overwrite 'old'? ");
}

#[test]
fn test_cp_update_none_interactive_prompt_no() {
    let (at, mut ucmd) = at_and_ucmd!();
    let old_file = "old";
    let new_file = "new";

    at.write(old_file, "old content");
    at.write(new_file, "new content");

    ucmd.args(&["-i", "--update=none", new_file, old_file])
        .succeeds()
        .no_output();

    assert_eq!(at.read(old_file), "old content");
    assert_eq!(at.read(new_file), "new content");
}

#[test]
fn test_cp_context_without_selinux() {
    let warning = "cp: warning: ignoring --context; it requires an SELinux-enabled kernel\n";
    for (arg, stderr) in [
        ("--context=con", warning),
        ("--context=", warning),
        ("--context", ""),
        ("-Z", ""),
    ] {
        let scene = TestScenario::new(util_name!());
        scene.fixtures.mkdir("source");
        scene
            .fixtures
            .write("source/file", "copied data");
        scene
            .ucmd()
            .args(&[arg, "source/file", "dest"])
            .succeeds()
            .no_stdout()
            .stderr_is(stderr);
        assert_eq!(scene.fixtures.read("dest"), "copied data");

        scene
            .ucmd()
            .args(&[arg, "-R", "source", "tree"])
            .succeeds()
            .no_stdout()
            .stderr_is(stderr);
        assert_eq!(scene.fixtures.read("tree/file"), "copied data");
    }
}

// Regression test for https://github.com/uutils/coreutils/issues/9105.
// Absolute operands must not require resolving the current working directory.
// Test copying current directory (.) to an existing directory.
// This tests the special case where we copy the current directory
// to an existing directory, ensuring the directory name is properly
// stripped from the descendant path.
#[test]
fn test_cp_current_directory_to_existing_directory() {
    let (at, mut ucmd) = at_and_ucmd!();

    // Create source directory with files
    at.mkdir("source_dir");
    at.touch("source_dir/file1.txt");
    at.touch("source_dir/file2.txt");
    at.mkdir("source_dir/subdir");
    at.touch("source_dir/subdir/file3.txt");

    // Create existing destination directory
    at.mkdir("dest_dir");

    // Copy current directory (.) to existing directory
    // This should copy the contents of source_dir to dest_dir
    ucmd.current_dir(at.plus("source_dir"))
        .args(&["-r", ".", "../dest_dir"])
        .succeeds();

    // Verify files were copied correctly
    assert!(at.file_exists("dest_dir/file1.txt"));
    assert!(at.file_exists("dest_dir/file2.txt"));
    assert!(at.dir_exists("dest_dir/subdir"));
    assert!(at.file_exists("dest_dir/subdir/file3.txt"));

    // Verify the directory structure is correct (no extra nesting)
    assert!(!at.file_exists("dest_dir/source_dir/file1.txt"));
}

// Test copying current directory (.) to a new directory.
// This should create the new directory and copy contents.
#[test]
fn test_cp_current_directory_to_new_directory() {
    let (at, mut ucmd) = at_and_ucmd!();

    // Create source directory with files
    at.mkdir("source_dir");
    at.touch("source_dir/file1.txt");
    at.touch("source_dir/file2.txt");
    at.mkdir("source_dir/subdir");
    at.touch("source_dir/subdir/file3.txt");

    // Copy current directory (.) to new directory
    ucmd.current_dir(at.plus("source_dir"))
        .args(&["-r", ".", "../new_dest_dir"])
        .succeeds();

    // Verify the new directory was created
    assert!(at.dir_exists("new_dest_dir"));

    // Verify files were copied correctly
    assert!(at.file_exists("new_dest_dir/file1.txt"));
    assert!(at.file_exists("new_dest_dir/file2.txt"));
    assert!(at.dir_exists("new_dest_dir/subdir"));
    assert!(at.file_exists("new_dest_dir/subdir/file3.txt"));
}

// Regression test for Launchpad #2167118:
// When copying current directory (.), files or directories inside it that share
// the same name as the current directory itself must not be stripped to empty paths.
#[test]
fn test_cp_current_directory_with_entry_matching_parent_basename() {
    let (at, mut ucmd) = at_and_ucmd!();

    at.mkdir("demo");
    at.touch("demo/file");
    at.touch("demo/demo"); // file has the same name as parent directory

    // Copy current directory (.) to a new directory (reproducer from LP #2167118)
    ucmd.current_dir(at.plus("demo"))
        .args(&["-R", ".", "../out"])
        .succeeds();

    assert!(at.file_exists("out/file"));
    assert!(at.file_exists("out/demo"));

    // Also test copying to an already existing destination directory
    at.mkdir("existing_out");
    let mut ucmd2 = uutests::new_ucmd!();
    ucmd2
        .current_dir(at.plus("demo"))
        .args(&["-R", ".", "../existing_out"])
        .succeeds();

    assert!(at.file_exists("existing_out/file"));
    assert!(at.file_exists("existing_out/demo"));
}

// Test copying current directory (.) with verbose output.
// This ensures the verbose output shows the correct paths.
#[test]
fn test_cp_current_directory_verbose() {
    let (at, mut ucmd) = at_and_ucmd!();

    // Create source directory with files
    at.mkdir("source_dir");
    at.touch("source_dir/file1.txt");
    at.touch("source_dir/file2.txt");

    // Create existing destination directory
    at.mkdir("dest_dir");

    // Copy current directory (.) to existing directory with verbose output
    let result = ucmd
        .current_dir(at.plus("source_dir"))
        .args(&["-rv", ".", "../dest_dir"])
        .succeeds();

    // Verify files were copied
    assert!(at.file_exists("dest_dir/file1.txt"));
    assert!(at.file_exists("dest_dir/file2.txt"));

    // Check that verbose output shows correct paths
    let output = result.stdout_str();
    // The verbose output should show the files being copied
    // The exact path format may vary, so we check for the file names
    assert!(output.contains("file1.txt"));
    assert!(output.contains("file2.txt"));
    // Also check that the destination directory is mentioned
    assert!(output.contains("dest_dir"));
}

// Test copying current directory (.) with preserve attributes.
// This ensures attributes are preserved when copying the current directory.
// Test that copying current directory (.) to itself is disallowed.
// This should fail with an appropriate error message.
#[test]
fn test_cp_current_directory_to_itself_disallowed() {
    let (at, mut ucmd) = at_and_ucmd!();

    // Create a directory
    at.mkdir("test_dir");
    at.touch("test_dir/file1.txt");

    // Try to copy current directory (.) to itself
    ucmd.current_dir(at.plus("test_dir"))
        .args(&["-r", ".", "."])
        .fails()
        .stderr_contains("cannot copy a directory");
}

// Test copying current directory (.) with symlinks.
// This ensures symlinks are handled correctly when copying the current directory.
#[test]
fn test_cp_current_directory_with_symlinks() {
    let (at, mut ucmd) = at_and_ucmd!();

    // Create source directory with files and symlinks
    at.mkdir("source_dir");
    at.touch("source_dir/file1.txt");
    at.symlink_file("file1.txt", "source_dir/link1.txt");
    at.mkdir("source_dir/subdir");
    at.touch("source_dir/subdir/file2.txt");
    at.symlink_file("../file1.txt", "source_dir/subdir/link2.txt");

    // Create existing destination directory
    at.mkdir("dest_dir");

    // Copy current directory (.) to existing directory
    ucmd.current_dir(at.plus("source_dir"))
        .args(&["-r", ".", "../dest_dir"])
        .succeeds();

    // Verify files and symlinks were copied correctly
    assert!(at.file_exists("dest_dir/file1.txt"));
    assert!(at.is_symlink("dest_dir/link1.txt"));
    assert!(at.dir_exists("dest_dir/subdir"));
    assert!(at.file_exists("dest_dir/subdir/file2.txt"));
    assert!(at.is_symlink("dest_dir/subdir/link2.txt"));
}

#[test]
fn test_cp_no_preserve_target_directory() {
    /* Expected result:
    ├── a
    │   └── b
    │       └── c
    │           └── d
    │               └── f1
    ├── d
    │   └── f1
    └── e
        ├── b
        │   └── c
        │       └── d
        │           ├── c
        │           │   └── d
        │           │       └── f1
        │           └── f1
        ├── d
        │   └── f1
        ├── f2
        └── f3
     */

    let ts = TestScenario::new(util_name!());
    let at = &ts.fixtures;
    at.mkdir_all("a/b/c/d");
    at.touch("a/b/c/d/f1");
    ts.ucmd()
      .args(&["-rT", "a", "e"])
      .succeeds();
    at.touch("e/f2");
    ts.ucmd()
      .args(&["-rT", "a/", "e/"])
      .succeeds();
    at.touch("e/f3");
    ts.ucmd()
      .args(&["-rvT", "a/b/c", "e/"])
      .succeeds();
    ts.ucmd()
      .args(&["-rvT", "a/b/", "e/b/c/d/"])
      .succeeds();
    ts.ucmd()
      .args(&["-rT", "a/b/c", "."])
      .succeeds();
    assert!(!at.dir_exists("e/a"));
    assert!(at.file_exists("e/b/c/d/f1"));
    assert!(at.file_exists("e/b/c/d/c/d/f1"));
    assert!(!at.dir_exists("e/c"));
    assert!(!at.dir_exists("e/c/d/b"));
    assert!(at.file_exists("e/d/f1"));
    assert!(at.file_exists("./d/f1"));
    assert!(at.file_exists("e/f2"));
    assert!(at.file_exists("e/f3"));
}

#[test]
fn test_cp_recurse_verbose_output() {
    let source_dir = "source_dir";
    let target_dir = "target_dir";
    let file = "file";

    let output = format!(
        "'{source_dir}' -> '{target_dir}'\n'{source_dir}\\{file}' -> '{target_dir}\\{file}'\n"
    );
    let (at, mut ucmd) = at_and_ucmd!();

    at.mkdir(source_dir);
    at.touch(format!("{source_dir}/{file}"));

    ucmd.arg(source_dir)
        .arg(target_dir)
        .arg("-r")
        .arg("--verbose")
        .succeeds()
        .no_stderr()
        .stdout_is(output);
}

#[test]
fn test_cp_recurse_verbose_output_with_symlink() {
    let source_dir = "source_dir";
    let target_dir = "target_dir";
    let file = "file";
    let symlink = "symlink";

    let output = format!(
        "'{source_dir}' -> '{target_dir}'\n'{source_dir}\\{symlink}' -> '{target_dir}\\{symlink}'\n"
    );
    let (at, mut ucmd) = at_and_ucmd!();

    at.mkdir(source_dir);
    at.touch(file);
    at.symlink_file(
        file,
        format!("{source_dir}/{symlink}").as_str(),
    );

    ucmd.arg(source_dir)
        .arg(target_dir)
        .arg("-r")
        .arg("--verbose")
        .succeeds()
        .no_stderr()
        .stdout_is(output);
}

#[test]
fn test_cp_recurse_verbose_output_with_symlink_already_exists() {
    let source_dir = "source_dir";
    let target_dir = "target_dir";
    let file = "file";
    let symlink = "symlink";

    let output = format!(
        "removed '{target_dir}\\{symlink}'\n'{source_dir}\\{symlink}' -> '{target_dir}\\{symlink}'\n"
    );
    let (at, mut ucmd) = at_and_ucmd!();

    at.mkdir(source_dir);
    at.touch(file);
    at.symlink_file(
        file,
        format!("{source_dir}/{symlink}").as_str(),
    );
    at.mkdir(target_dir);
    at.symlink_file(
        file,
        format!("{target_dir}/{symlink}").as_str(),
    );

    ucmd.arg(source_dir)
        .arg(target_dir)
        .arg("-r")
        .arg("--verbose")
        .arg("-T")
        .succeeds()
        .no_stderr()
        .stdout_is(output);
}

#[test]
fn test_cp_circular_symbolic_links_in_directory() {
    let source_dir = "source_dir";
    let target_dir = "target_dir";
    let (at, mut ucmd) = at_and_ucmd!();
    let separator = std::path::MAIN_SEPARATOR_STR;

    at.mkdir(source_dir);
    at.symlink_file(
        format!("{source_dir}/a").as_str(),
        format!("{source_dir}/b").as_str(),
    );
    at.symlink_file(
        format!("{source_dir}/b").as_str(),
        format!("{source_dir}/a").as_str(),
    );

    ucmd.arg(source_dir)
        .arg(target_dir)
        .arg("-rL")
        .fails_with_code(1)
        .stderr_contains(format!(
            "IO error for operation on {source_dir}{separator}a"
        ))
        .stderr_contains(format!(
            "IO error for operation on {source_dir}{separator}b"
        ));
}

// Covers the happy path for issue #9750: when chown succeeds (src owner ==
// current user), `cp -p` preserves setuid/setgid. The failure-path behavior —
// stripping setuid/setgid when chown cannot preserve ownership — requires a
// multi-user setup (source owned by a different uid, cp run as non-root) and
// is exercised by GNU's test suite; documenting here as future coverage.
// A non-root user cannot give the copy root's ownership. Like GNU, that
// permission failure is not reported.
// The setuid/setgid bits are only applied once the ownership has been set
// (like GNU), so a mode-preserving copy must still end up with them, while a
// plain copy drops them.
// Regression guard for issue #10011: cp now creates the destination with
// mode 0o600 instead of the umask-derived 0o666, so another user in a
// shared directory cannot open the file through its permissive initial
// mode before cp applies the final permissions. The final mode must still
// match the source mode masked by the running umask, so no user-visible
// behavior changes.
// Sanity check for the `-P` happy path: a symlink source is copied as a
// symlink, not by following it. The actual `O_NOFOLLOW` invariant for
// issue #10017 (path swap to a symlink between lstat and open) cannot be
// raced deterministically from a unit test; that is locked in by the
// strace check in util/check-safe-traversal.sh, which fails if a future
// change drops `O_NOFOLLOW` from the source open under `-P`.
// Regression for GNU tests/cp/deref-slink: when the destination exists as
// a symlink, `cp -d` (which implies --no-dereference for the source) must
// still follow the destination symlink and overwrite the link's target.
// `-P`/`-d` only forbids dereferencing on the source side; applying
// O_NOFOLLOW to the dest open broke this and surfaced as ELOOP.
// Regression for GNU tests/cp/acl: `cp -p` must preserve POSIX ACLs on
// Linux. ACLs are part of GNU's `mode` preservation, not its `xattr`
// preservation, so the default-no-xattr change in #9704 must not strip
// them. Only runs when `setfacl` is available so non-ACL filesystems and
// non-Linux CI do not flag spurious failures.
// `cp -r` without -p only copies the mode bits of the directories it
// creates, like GNU; it must not copy their access or default ACLs.
// `cp -rp` preserves them, as ACLs are part of the mode.
#[test]
fn test_progressbar_inexistent_source() {
    let (_, mut ucmd) = at_and_ucmd!();
    ucmd.arg("-g")
        .arg("inexistent1")
        .arg("inexistent2")
        .fails_with_code(1)
        .stderr_contains("cp: cannot stat 'inexistent1': No such file or directory");
}
